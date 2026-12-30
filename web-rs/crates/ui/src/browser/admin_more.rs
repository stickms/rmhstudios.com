//! What the desk's script does not say by itself: the sweep's preview and its undo, securing an account, the coin form's
//! rules, and a status that sends as it is chosen (`pages/admin/member.rs`, `queues.rs`, `safety.rs`). Its words are the
//! server's, written beside what it works on.

use leptos::task::spawn_local;
use serde_json::{Value, json};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, HtmlFormElement, HtmlInputElement, HtmlSelectElement, HtmlTextAreaElement};

use super::dom::{all, find, set_attr};
use super::{api, document, lazy, listen, page_locale};
use crate::address::segment;
use crate::calc::html::esc;
use crate::islands::dialogs::Confirm;
use crate::islands::toast;

pub fn attach() {
    let Ok(Some(desk)) = document().query_selector("[data-desk]") else { return };
    listen(&desk, "input", false, move |event| typed(&event));
    listen(&desk, "change", false, move |event| changed(&event));
    let heard = desk.clone();
    listen(&desk, "submit", false, move |event| submitted(&heard, &event));
    let heard = desk.clone();
    listen(&desk, "click", false, move |event| clicked(&heard, &event));
    if let Some(at) = find::<Element>(&desk, "[data-reveal]") {
        at.scroll_into_view();
    }
}

fn target(event: &Event) -> Option<Element> {
    event.target()?.dyn_into::<Element>().ok()
}

fn near(of: &Element, selector: &str) -> Option<Element> {
    of.closest(selector).ok().flatten()
}

fn attr(of: &Element, name: &str) -> String {
    of.get_attribute(name).unwrap_or_default()
}

fn value(within: &Element, selector: &str) -> String {
    let Some(at) = find::<Element>(within, selector) else { return String::new() };
    if let Some(input) = at.dyn_ref::<HtmlInputElement>() {
        input.value()
    } else if let Some(area) = at.dyn_ref::<HtmlTextAreaElement>() {
        area.value()
    } else {
        at.dyn_ref::<HtmlSelectElement>().map(HtmlSelectElement::value).unwrap_or_default()
    }
}

fn checked(within: &Element, selector: &str) -> bool {
    find::<HtmlInputElement>(within, selector).is_some_and(|i| i.checked())
}

fn typed(event: &Event) {
    let Some(at) = target(event) else { return };
    if let Some(input) = at.dyn_ref::<HtmlInputElement>()
        && at.has_attribute("data-handle")
    {
        let clean: String = input
            .value()
            .to_lowercase()
            .chars()
            .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '_')
            .collect();
        if clean != input.value() {
            input.set_value(&clean);
        }
    }
    if let Some(form) = near(&at, "[data-coins]") {
        coins(&form);
    }
}

fn changed(event: &Event) {
    let Some(at) = target(event) else { return };
    if let Some(form) = near(&at, "[data-coins]") {
        coins(&form);
    } else if near(&at, "[data-autosend]").is_some() {
        if let Some(form) = near(&at, "form").and_then(|f| f.dyn_into::<HtmlFormElement>().ok()) {
            let _ = form.request_submit();
        }
    } else if let Some(select) = at.dyn_ref::<HtmlSelectElement>()
        && at.has_attribute("data-link")
    {
        let Some(hidden) = at.next_element_sibling().and_then(|h| h.dyn_into::<HtmlInputElement>().ok()) else {
            return;
        };
        let kind = select.selected_options().item(0).and_then(|o| o.get_attribute("data-kind"));
        set_attr(&hidden, "name", kind.as_deref());
        hidden.set_value(&select.value());
    }
}

/// The coin form: a large amount is typed again, a correction needs its note, the button says which way, and each
/// different request has a key of its own, so that sending one twice moves coins once.
fn coins(form: &Element) {
    let amount = value(form, "[name=amount]").parse::<u64>().unwrap_or(0);
    let large = amount > 100_000;
    if let Some(again) = find::<Element>(form, "[data-retype]") {
        set_attr(&again, "hidden", (!large).then_some(""));
        if let Some(field) = find::<HtmlInputElement>(&again, "input") {
            field.set_required(large);
            field.set_pattern(&amount.to_string());
            let wrong = large && !field.value().is_empty() && field.value().parse::<u64>().ok() != Some(amount);
            field.set_custom_validity(if wrong { "≠" } else { "" });
            if !large {
                field.set_value("");
            }
        }
    }
    let correction = value(form, "[name=reason]") == "correction";
    if let Some(note) = find::<HtmlTextAreaElement>(form, "[name=note]") {
        note.set_required(correction);
    }
    let remove = checked(form, "[name=direction][value=remove]");
    for (on, what) in [(correction, "correction"), (remove, "remove")] {
        for shown in all::<Element>(form, &["[data-when=", what, "]"].concat()) {
            set_attr(&shown, "hidden", (!on).then_some(""));
        }
        for gone in all::<Element>(form, &["[data-unless=", what, "]"].concat()) {
            set_attr(&gone, "hidden", on.then_some(""));
        }
    }
    if let Some(key) = find::<HtmlInputElement>(form, "[name=key]") {
        let part = || format!("{:013x}", (js_sys::Math::random() * 4_503_599_627_370_496.0) as u64);
        key.set_value(&[part(), part()].concat());
    }
}

async fn agreed(title: String, about: String, yes: String, danger: bool) -> bool {
    let question = Confirm {
        title,
        description: (!about.is_empty()).then_some(about),
        confirm_label: (!yes.is_empty()).then_some(yes),
        danger,
        ..Confirm::default()
    };
    match lazy::confirm(question).await {
        Ok(asked) => asked.await,
        Err(_) => false,
    }
}

/// The answer, or what the server said in refusing.
async fn post(path: &str, body: Option<Value>) -> Result<Value, Value> {
    let body = body.map(|b| JsValue::from_str(&b.to_string()));
    let headers: &[(&str, &str)] = if body.is_some() { &[("content-type", "application/json")] } else { &[] };
    match api::raw("POST", path, body, headers, Some(60_000)).await {
        Ok(answer) if answer.ok() => Ok(answer.body),
        Ok(answer) => Err(answer.body),
        Err(_) => Err(Value::Null),
    }
}

fn words(desk: &Element) -> Option<Element> {
    find::<Element>(desk, "[data-sweep-words]")
}

/// Why a sweep was refused (`sweepRefusalText`).
fn refusal(words: &Element, said: &Value) -> String {
    said["reason"]
        .as_str()
        .and_then(|reason| words.get_attribute(&["data-r-", reason].concat()))
        .or_else(|| said["error"].as_str().map(str::to_owned))
        .unwrap_or_else(|| attr(words, "data-r-generic"))
}

fn submitted(desk: &Element, event: &Event) {
    let Some(form) = target(event).and_then(|t| t.dyn_into::<HtmlFormElement>().ok()) else { return };
    if form.has_attribute("data-sweep") {
        event.prevent_default();
        preview(desk.clone(), form);
    } else if form.has_attribute("data-secure") {
        event.prevent_default();
        secure(form);
    }
}

fn busy(form: &Element) -> bool {
    if form.has_attribute("data-busy") {
        return true;
    }
    set_attr(form, "data-busy", Some(""));
    false
}

fn preview(desk: Element, form: HtmlFormElement) {
    let Some(sweeping) = near(&form, "[data-sweeping]") else { return };
    // Its words are beside the form: the record is drawn with them.
    let Some(words) = find::<Element>(&sweeping, "[data-sweep-words]").or_else(|| words(&desk)) else { return };
    let ticks = |name: &str| checked(&form, &["[name=", name, "]"].concat());
    let (posts, replies) = (ticks("includePosts"), ticks("includeReplies"));
    if (!posts && !replies) || busy(&form) {
        return;
    }
    let hours: f64 = value(&form, "[name=window]").parse().unwrap_or(24.0);
    let now = js_sys::Date::now();
    let iso = |ms: f64| String::from(js_sys::Date::new(&JsValue::from_f64(ms)).to_iso_string());
    let body = json!({
        "subjectId": attr(&sweeping, "data-subject"),
        "from": iso(now - hours * 3_600_000.0),
        "to": iso(now),
        "includePosts": posts,
        "includeReplies": replies,
        "reason": value(&form, "[name=reason]").trim(),
        "strike": ticks("strike"),
    });
    spawn_local(async move {
        let answer = post("/api/admin/sweeps", Some(body)).await;
        set_attr(&form, "data-busy", None);
        match answer {
            Ok(found) => {
                let Some(out) = find::<Element>(&sweeping, "[data-preview]") else { return };
                out.set_inner_html(&drawn(&words, &found));
                set_attr(&form, "hidden", Some(""));
            }
            Err(said) => {
                toast::error(refusal(&words, &said));
            }
        }
    });
}

fn count(value: &Value) -> String {
    value.as_u64().unwrap_or(0).to_string()
}

fn drawn(words: &Element, found: &Value) -> String {
    let p = &found["preview"];
    let account = &p["account"];
    let say = |name: &str| attr(words, name);
    let total = count(&p["total"]);
    let over = p["overLimit"].as_bool().unwrap_or(false);
    let mut html = String::from("<div class=\"dk-form\">");
    let counts =
        say("data-counts").replace("{{posts}}", &count(&p["posts"])).replace("{{replies}}", &count(&p["replies"]));
    html.extend(["<p><b>", &esc(&say("data-preview-title")), "</b></p><p>", &esc(&counts), "</p>"]);
    if over {
        html.extend(["<p class=\"ad-bad\" role=\"alert\">", &esc(&say("data-over")), "</p>"]);
    }
    let strikes = say("data-strikes")
        .replace("{{total}}", &count(&account["strikes"]))
        .replace("{{active}}", &count(&account["activeStrikes"]));
    html.push_str("<dl class=\"ad-facts\">");
    for (label, said) in [
        ("data-age-label", say("data-age").replace("{{days}}", &count(&account["ageDays"]))),
        ("data-strikes-label", strikes),
        ("data-engaged-label", count(&p["engaged"])),
    ] {
        html.extend(["<div><dt>", &esc(&say(label)), "</dt><dd>", &esc(&said), "</dd></div>"]);
    }
    html.push_str("</dl>");
    if let Some(sample) = p["sample"].as_array().filter(|s| !s.is_empty()) {
        html.extend(["<p class=\"dk-note\">", &esc(&say("data-sample-title")), "</p><ul class=\"ad-list\">"]);
        for item in sample {
            let text = item["excerpt"]
                .as_str()
                .filter(|t| !t.is_empty())
                .map_or_else(|| say("data-sample-empty"), str::to_owned);
            let kind = if item["entityType"] == "rmhark" { "data-sample-post" } else { "data-sample-reply" };
            let day: String = item["createdAt"].as_str().unwrap_or_default().chars().take(10).collect();
            html.extend([
                "<li><p class=\"ad-pre\">",
                &esc(&text),
                "</p><p class=\"dk-note\">",
                &esc(&say(kind)),
                " · ",
                &esc(&day),
                "</p></li>",
            ]);
        }
        html.push_str("</ul>");
    }
    let handle = account["handle"].as_str().map_or_else(|| say("data-subject-label"), str::to_owned);
    let users = [say("data-users").as_str(), "?q=", &segment(&handle)].concat();
    html.extend([
        "<p class=\"dk-note\">",
        &esc(&say("data-ban-hint")),
        " <a href=\"",
        &esc(&users),
        "\">",
        &esc(&say("data-ban-link")),
        "</a></p>",
    ]);
    let start = say("data-start").replace("{{number}}", &total);
    let mut about = say("data-confirm-body");
    if account["old"].as_bool().unwrap_or(false) {
        about = [about, say("data-confirm-old").replace("{{days}}", &count(&account["ageDays"]))].join(" ");
    }
    let disabled = if over || total == "0" { " disabled" } else { "" };
    html.extend([
        "<p class=\"dk-line\"><button type=\"button\" class=\"dk-btn\" data-sweep-back>",
        &esc(&say("data-back")),
        "</button><button type=\"button\" class=\"dk-btn dk-btn--primary\" data-sweep-start=\"",
        &esc(found["sweep"]["id"].as_str().unwrap_or_default()),
        "\" data-ask=\"",
        &esc(&say("data-confirm-title").replace("{{number}}", &total)),
        "\" data-about=\"",
        &esc(&about),
        "\" data-yes=\"",
        &esc(&say("data-confirm-yes")),
        "\"",
        disabled,
        ">",
        &esc(&start),
        "</button></p></div>",
    ]);
    html
}

fn clicked(desk: &Element, event: &Event) {
    let Some(at) = target(event) else { return };
    if let Some(back) = near(&at, "[data-sweep-back]") {
        if let Some(sweeping) = near(&back, "[data-sweeping]") {
            close(&sweeping);
        }
    } else if let Some(button) = near(&at, "[data-sweep-start]") {
        start(desk.clone(), button);
    } else if let Some(button) = near(&at, "[data-undo]") {
        undo(desk.clone(), button);
    }
}

/// The form back, the preview gone.
fn close(sweeping: &Element) {
    if let Some(out) = find::<Element>(sweeping, "[data-preview]") {
        out.set_inner_html("");
    }
    if let Some(form) = find::<Element>(sweeping, "[data-sweep]") {
        set_attr(&form, "hidden", None);
    }
}

fn start(desk: Element, button: Element) {
    let Some(sweeping) = near(&button, "[data-sweeping]") else { return };
    let Some(words) = find::<Element>(&sweeping, "[data-sweep-words]").or_else(|| words(&desk)) else { return };
    if busy(&button) {
        return;
    }
    spawn_local(async move {
        let yes = agreed(attr(&button, "data-ask"), attr(&button, "data-about"), attr(&button, "data-yes"), true).await;
        if yes {
            let path = ["/api/admin/sweeps/", &segment(&attr(&button, "data-sweep-start"))].concat();
            match post(&path, None).await {
                Ok(_) => {
                    toast::success(attr(&words, "data-started"));
                    if let Some(form) = find::<HtmlFormElement>(&sweeping, "[data-sweep]") {
                        form.reset();
                    }
                    close(&sweeping);
                    if let Some(fold) = near(&sweeping, "details") {
                        set_attr(&fold, "open", None);
                    }
                }
                Err(said) => {
                    toast::error(refusal(&words, &said));
                }
            }
        }
        set_attr(&button, "data-busy", None);
    });
}

fn undo(desk: Element, button: Element) {
    let Some(words) = words(&desk) else { return };
    if busy(&button) {
        return;
    }
    spawn_local(async move {
        if agreed(attr(&button, "data-ask"), attr(&button, "data-about"), attr(&button, "data-yes"), false).await {
            match post(&attr(&button, "data-undo"), None).await {
                Ok(_) => {
                    toast::success(attr(&button, "data-said"));
                    super::admin::draw_again(desk);
                }
                Err(said) => {
                    toast::error(refusal(&words, &said));
                }
            }
        }
        set_attr(&button, "data-busy", None);
    });
}

/// `SecureAccountSection`'s one act: asks, does it, and says what was cut.
fn secure(form: HtmlFormElement) {
    let groups: Vec<String> =
        all::<HtmlInputElement>(&form, "[name=groups]:checked").iter().map(HtmlInputElement::value).collect();
    let reason = value(&form, "[name=reason]").trim().to_owned();
    if groups.is_empty() || reason.is_empty() || busy(&form) {
        return;
    }
    let beside = form.parent_element();
    spawn_local(async move {
        if agreed(attr(&form, "data-ask"), attr(&form, "data-about"), attr(&form, "data-yes"), true).await {
            let answer = post(&attr(&form, "data-secure"), Some(json!({ "groups": groups, "reason": reason }))).await;
            match answer {
                Ok(done) => {
                    if let Some(beside) = beside {
                        said(&beside, &groups, &done);
                    }
                    if let Some(area) = find::<HtmlTextAreaElement>(&form, "[name=reason]") {
                        area.set_value("");
                    }
                }
                Err(refused) => {
                    let words = refused["error"].as_str().map_or_else(|| attr(&form, "data-failed"), str::to_owned);
                    toast::error(words);
                }
            }
        }
        set_attr(&form, "data-busy", None);
    });
}

fn said(beside: &Element, groups: &[String], done: &Value) {
    let (Some(out), Some(words)) =
        (find::<Element>(beside, "[data-result]"), find::<Element>(beside, "[data-secured]"))
    else {
        return;
    };
    let has = |group: &str| groups.iter().any(|g| g == group);
    let at = js_sys::Date::new(&JsValue::from_str(done["at"].as_str().unwrap_or_default()));
    let when: String = at.to_locale_string(page_locale().code, &js_sys::Object::new()).into();
    let line = |name: &str, key: &str| attr(&words, name).replace("{{count}}", &count(&done[key]));
    let mut lines = Vec::new();
    if has("sessions") {
        lines.push(line("data-sessions", "sessions"));
    }
    if has("tokens") {
        lines.push(line("data-api-keys", "apiKeys"));
        lines.push(line("data-rmhcode", "rmhCodeTokens"));
    }
    if has("webhooks") {
        lines.push(line("data-webhooks", "webhooks"));
    }
    if has("calendar") {
        let rotated = done["calendarRotated"].as_bool().unwrap_or(false);
        lines.push(attr(&words, if rotated { "data-calendar-yes" } else { "data-calendar-no" }));
    }
    let mut html =
        ["<p><b>", &esc(&attr(&words, "data-secured").replace("{{when}}", &when)), "</b></p><ul class=\"ad-list\">"]
            .concat();
    for line in lines {
        html.extend(["<li>", &esc(&line), "</li>"]);
    }
    html.push_str("</ul>");
    out.set_inner_html(&html);
}
