//! What the member record and the deletions page do that the desk's markup cannot say (`pages/admin/people.rs`,
//! `deletions.rs`): an e-mail search goes to the lookup, the coins' idempotency key, the secure-account result, the
//! two steps of a spam sweep, and an erasure whose answer says whether it worked. Its words are in the markup.

use leptos::task::spawn_local;
use serde_json::{Value, json};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, HtmlInputElement, HtmlSelectElement, HtmlTextAreaElement};

use super::dom::{all, find, set_attr};
use super::{api, document, lazy, listen, stay, window};
use crate::address::segment;
use crate::calc::html::esc;
use crate::islands::dialogs::Confirm;
use crate::islands::toast;

pub fn attach() {
    let Ok(Some(desk)) = document().query_selector("[data-desk]") else { return };
    // Caught on the way down, before the desk reads the form.
    let heard = desk.clone();
    listen(&desk, "submit", true, move |event| submit(&heard, &event));
    listen(&desk, "click", false, |event| click(&event));
    listen(&desk, "input", false, |event| input(&event));
    listen(&desk, "change", false, |event| input(&event));
}

fn target(event: &Event) -> Option<Element> {
    event.target()?.dyn_into::<Element>().ok()
}

fn attr(element: &Element, name: &str) -> String {
    element.get_attribute(name).unwrap_or_default()
}

fn value(form: &Element, name: &str) -> String {
    let Some(field) = find::<Element>(form, &["[name=", name, "]"].concat()) else { return String::new() };
    if let Some(input) = field.dyn_ref::<HtmlInputElement>() {
        input.value()
    } else if let Some(area) = field.dyn_ref::<HtmlTextAreaElement>() {
        area.value()
    } else {
        field.dyn_ref::<HtmlSelectElement>().map(HtmlSelectElement::value).unwrap_or_default()
    }
}

fn ticked(form: &Element, name: &str) -> bool {
    find::<HtmlInputElement>(form, &["[name=", name, "]"].concat()).is_some_and(|i| i.checked())
}

/// What the server would refuse about a coin adjustment, said by the browser before it is sent: a correction with no
/// note, and a large amount not typed the second time (`lib/economy/adjustments.ts`).
fn check_coins(form: &Element) {
    let note = value(form, "note");
    let unsaid = value(form, "reason") == "correction" && note.trim().is_empty();
    if let Some(area) = find::<HtmlTextAreaElement>(form, "[name=note]") {
        area.set_custom_validity(&if unsaid { attr(form, "data-need-note") } else { String::new() });
    }
    let amount: f64 = super::dom::parsed(&value(form, "amount"));
    let again: f64 = super::dom::parsed(&value(form, "confirmAmount"));
    let unconfirmed = amount > super::dom::parsed(&attr(form, "data-over")) && again != amount;
    if let Some(input) = find::<HtmlInputElement>(form, "[name=confirmAmount]") {
        input.set_custom_validity(&if unconfirmed { attr(form, "data-need-amount") } else { String::new() });
    }
}

fn input(event: &Event) {
    if let Some(form) = target(event).and_then(|t| t.closest("form[data-coins]").ok().flatten()) {
        check_coins(&form);
    }
    // A preview is of the form as it was: once a field changes, what it offered to remove is gone.
    if let Some(form) = target(event).and_then(|t| t.closest("form[data-sweep]").ok().flatten())
        && let Some(out) = find::<Element>(&form, ".dk-said")
    {
        out.set_inner_html("");
    }
    let Some(field) = event.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else { return };
    if field.has_attribute("data-lower") {
        let typed = field.value();
        let clean: String =
            typed.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').map(|c| c.to_ascii_lowercase()).collect();
        if clean != typed {
            field.set_value(&clean);
        }
    }
}

fn draw_again_from(at: &Element) {
    if let Ok(Some(desk)) = at.closest("[data-desk]") {
        super::admin::draw_again(desk);
    }
}

fn submit(desk: &Element, event: &Event) {
    let Some(form) = target(event) else { return };
    if let Some(search) = find::<HtmlInputElement>(&form, "[data-people-search]") {
        let typed = search.value();
        let typed = typed.trim();
        if typed.find('@').is_some_and(|at| at > 0) {
            // An e-mail address never goes in an address: the lookup takes it by hand-over.
            event.prevent_default();
            if let Ok(Some(store)) = window().session_storage() {
                let _ = store.set_item("rmh:lookup", typed);
            }
            let to = find::<Element>(desk, "[data-people-words]").map(|w| attr(&w, "data-lookup")).unwrap_or_default();
            stay::go(&to);
        }
    } else if form.has_attribute("data-coins") {
        coins(&form);
    } else if form.has_attribute("data-secure") {
        event.prevent_default();
        secure(form);
    } else if form.has_attribute("data-sweep") {
        event.prevent_default();
        preview(form);
    }
}

/// One key for one set of values: a retry applies once, an edited form is a new request.
fn coins(form: &Element) {
    let said = ["direction", "amount", "confirmAmount", "reason", "note"].map(|n| value(form, n)).join("\u{1}");
    if form.get_attribute("data-sig").as_deref() == Some(&said) {
        return;
    }
    let _ = form.set_attribute("data-sig", &said);
    let at = js_sys::Date::now() as u64;
    let random = (js_sys::Math::random() * 1e15) as u64;
    if let Some(key) = find::<HtmlInputElement>(form, "[name=key]") {
        key.set_value(&format!("desk-{at}-{random}"));
    }
}

async fn agreed(title: String, about: String, yes: String) -> bool {
    let question = Confirm {
        title,
        description: (!about.is_empty()).then_some(about),
        confirm_label: Some(yes),
        danger: true,
        ..Confirm::default()
    };
    match lazy::confirm(question).await {
        Ok(answer) => answer.await,
        Err(_) => false,
    }
}

/// A refused sweep call in words: its `reason`, else what the server said.
fn refused(form: &Element, body: &Value) -> String {
    body["reason"]
        .as_str()
        .and_then(|r| form.get_attribute(&["data-refusal-", r].concat()))
        .unwrap_or_else(|| attr(form, "data-refusal-generic"))
}

async fn post(path: &str, body: Option<Value>) -> Result<Value, Value> {
    let body = body.map(|b| JsValue::from_str(&b.to_string()));
    let headers: &[(&str, &str)] = if body.is_some() { &[("content-type", "application/json")] } else { &[] };
    match api::raw("POST", path, body, headers, Some(60_000)).await {
        Ok(answer) if answer.ok() => Ok(answer.body),
        Ok(answer) => Err(answer.body),
        Err(_) => Err(Value::Null),
    }
}

fn secure(form: Element) {
    if form.has_attribute("data-busy") {
        return;
    }
    let groups: Vec<String> =
        all::<HtmlInputElement>(&form, "[name=groups]:checked").iter().map(HtmlInputElement::value).collect();
    let reason = value(&form, "reason");
    if groups.is_empty() || reason.trim().is_empty() {
        return;
    }
    spawn_local(async move {
        if !agreed(attr(&form, "data-ask"), attr(&form, "data-about"), attr(&form, "data-yes")).await {
            return;
        }
        let _ = form.set_attribute("data-busy", "");
        let outcome = post(&attr(&form, "data-secure"), Some(json!({ "groups": groups, "reason": reason }))).await;
        let _ = form.remove_attribute("data-busy");
        match outcome {
            Ok(done) => {
                if let Some(area) = find::<HtmlTextAreaElement>(&form, "[name=reason]") {
                    area.set_value("");
                }
                let when = dated(done["at"].as_str().unwrap_or_default());
                let count = |word: &str, key: &str| attr(&form, word).replace("{{count}}", &done[key].to_string());
                let mut lines = vec![attr(&form, "data-heading").replace("{{when}}", &when)];
                lines.push(count("data-sessions", "sessions"));
                lines.push(count("data-api-keys", "apiKeys"));
                lines.push(count("data-rmhcode", "rmhCodeTokens"));
                lines.push(count("data-webhooks", "webhooks"));
                let rotated = done["calendarRotated"].as_bool().unwrap_or(false);
                lines.push(attr(&form, if rotated { "data-calendar-yes" } else { "data-calendar-no" }));
                if let Some(out) = find::<Element>(&form, ".dk-said") {
                    out.set_inner_html(&lines.iter().map(|l| ["<p>", &esc(l), "</p>"].concat()).collect::<String>());
                    set_attr(&out, "data-filled", Some(""));
                }
                toast::success(lines.swap_remove(0));
                // The counts above are of before.
                draw_again_from(&form);
            }
            Err(body) => {
                toast::error(body["error"].as_str().map_or_else(|| attr(&form, "data-failed"), str::to_owned));
            }
        }
    });
}

fn preview(form: Element) {
    if form.has_attribute("data-busy") {
        return;
    }
    let posts = ticked(&form, "includePosts");
    let replies = ticked(&form, "includeReplies");
    if !posts && !replies {
        return;
    }
    let hours: f64 = super::dom::parsed(&value(&form, "window"));
    let now = js_sys::Date::now();
    let iso = |ms: f64| String::from(js_sys::Date::new(&JsValue::from_f64(ms)).to_iso_string());
    let body = json!({
        "subjectId": attr(&form, "data-sweep"),
        "from": iso(now - hours * 3_600_000.0),
        "to": iso(now),
        "includePosts": posts,
        "includeReplies": replies,
        "reason": value(&form, "reason").trim(),
        "strike": ticked(&form, "strike"),
    });
    let _ = form.set_attribute("data-busy", "");
    // The last preview goes now: its button must not be pressed while this one is on its way.
    if let Some(out) = find::<Element>(&form, ".dk-said") {
        out.set_inner_html("");
    }
    spawn_local(async move {
        let outcome = post("/api/admin/sweeps", Some(body)).await;
        let _ = form.remove_attribute("data-busy");
        match outcome {
            Ok(found) => show(&form, &found),
            Err(body) => {
                toast::error(refused(&form, &body));
            }
        }
    });
}

/// A moment as the reader writes one.
fn dated(at: &str) -> String {
    let date = js_sys::Date::new(&JsValue::from_str(at));
    date.to_locale_string(super::page_locale().code, &js_sys::Object::new()).into()
}

/// Step two: what the sweep would remove, and the button that starts it.
fn show(form: &Element, found: &Value) {
    let Some(out) = find::<Element>(form, ".dk-said") else { return };
    let p = &found["preview"];
    let account = &p["account"];
    let word = |name: &str| attr(form, name);
    let total = p["total"].to_string();
    let counts = word("data-counts")
        .replace("{{posts}}", &p["posts"].to_string())
        .replace("{{replies}}", &p["replies"].to_string());
    let strikes = word("data-strikes-value")
        .replace("{{total}}", &account["strikes"].to_string())
        .replace("{{active}}", &account["activeStrikes"].to_string());
    let row = |name: &str, value: &str| {
        ["<li><span class=\"dk-rows__what\">", &esc(name), "</span><b>", &esc(value), "</b></li>"].concat()
    };
    let over = p["overLimit"].as_bool().unwrap_or(false);
    let mut html = ["<h3>", &esc(&word("data-preview-title")), "</h3><p>", &esc(&counts), "</p>"].concat();
    if over {
        html += &["<p role=\"alert\" class=\"dk-empty\">", &esc(&word("data-over")), "</p>"].concat();
    }
    html += "<ul class=\"dk-rows dk-kv\">";
    html += &row(&word("data-age"), &word("data-age-days").replace("{{days}}", &account["ageDays"].to_string()));
    html += &row(&word("data-strikes"), &strikes);
    html += &row(&word("data-engaged"), &p["engaged"].to_string());
    html += "</ul>";
    if let Some(sample) = p["sample"].as_array().filter(|s| !s.is_empty()) {
        html += &["<h3>", &esc(&word("data-sample")), "</h3><ul class=\"dk-rows\">"].concat();
        for item in sample {
            let text =
                item["excerpt"].as_str().filter(|s| !s.is_empty()).map_or_else(|| word("data-empty"), str::to_owned);
            let kind = if item["entityType"] == "rmhark" { word("data-post") } else { word("data-reply") };
            html += &[
                "<li><div class=\"dk-rows__what\"><p dir=\"auto\">",
                &esc(&text),
                "</p><p class=\"dk-note\">",
                &esc(&kind),
                " · ",
                &esc(&dated(item["createdAt"].as_str().unwrap_or_default())),
                "</p></div></li>",
            ]
            .concat();
        }
        html += "</ul>";
    }
    html += &[
        "<p class=\"dk-note\">",
        &esc(&word("data-hint")),
        " <a href=\"",
        &esc(&word("data-record")),
        "\">",
        &esc(&word("data-ban-link")),
        "</a></p>",
    ]
    .concat();
    let start = word("data-start").replace("{{number}}", &total);
    let id = found["sweep"]["id"].as_str().unwrap_or_default();
    let dead = if over || total == "0" { " disabled" } else { "" };
    html += &[
        "<button type=\"button\" class=\"dk-btn dk-btn--danger\" data-sweep-start=\"",
        &esc(id),
        "\" data-number=\"",
        &esc(&total),
        "\" data-old-days=\"",
        &esc(&if account["old"].as_bool().unwrap_or(false) { account["ageDays"].to_string() } else { String::new() }),
        "\"",
        dead,
        ">",
        &esc(&start),
        "</button>",
    ]
    .concat();
    out.set_inner_html(&html);
}

fn click(event: &Event) {
    let Some(at) = target(event) else { return };
    let near = |selector: &str| at.closest(selector).ok().flatten();
    if let Some(button) = near("[data-sweep-start]") {
        let Some(form) = near("form[data-sweep]") else { return };
        spawn_local(async move {
            let number = attr(&button, "data-number");
            let mut about = attr(&form, "data-about");
            let days = attr(&button, "data-old-days");
            if !days.is_empty() {
                about = [about, attr(&form, "data-old").replace("{{days}}", &days)].join(" ");
            }
            if !agreed(attr(&form, "data-ask").replace("{{number}}", &number), about, attr(&form, "data-yes")).await {
                return;
            }
            set_attr(&button, "disabled", Some(""));
            let path = ["/api/admin/sweeps/", &segment(&attr(&button, "data-sweep-start"))].concat();
            match post(&path, None).await {
                Ok(_) => {
                    toast::success(attr(&form, "data-started"));
                    if let Some(out) = find::<Element>(&form, ".dk-said") {
                        out.set_inner_html("");
                    }
                }
                Err(body) => {
                    set_attr(&button, "disabled", None);
                    toast::error(refused(&form, &body));
                }
            }
        });
    } else if let Some(button) = near("[data-erase]") {
        if button.has_attribute("data-busy") {
            return;
        }
        spawn_local(async move {
            if !agreed(attr(&button, "data-ask"), attr(&button, "data-about"), attr(&button, "data-yes")).await {
                return;
            }
            let _ = button.set_attribute("data-busy", "");
            match post(&attr(&button, "data-erase"), None).await {
                Ok(done) if done["erased"] == true => {
                    toast::success(attr(&button, "data-done"));
                    draw_again_from(&button);
                }
                Ok(done) => {
                    toast::error(
                        attr(&button, "data-again").replace("{{name}}", done["errorName"].as_str().unwrap_or_default()),
                    );
                    let _ = button.remove_attribute("data-busy");
                    draw_again_from(&button);
                }
                Err(body) => {
                    toast::error(body["error"].as_str().map_or_else(|| attr(&button, "data-failed"), str::to_owned));
                    let _ = button.remove_attribute("data-busy");
                    draw_again_from(&button);
                }
            }
        });
    }
}
