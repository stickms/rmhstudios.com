//! The presses of /wallet, /progress and its comparison: what an element sends is in its attributes
//! (`pages/ledger.rs`), and the page is read again once the app has answered.

use serde_json::{Map, Value, json};
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use web_sys::{Element, Event, HtmlButtonElement, HtmlFormElement};

use super::dom::{all, find, set_attr};
use super::{api, document, field, lazy, listen, window};
use crate::calc::html::esc;
use crate::i18n::Locale;
use crate::islands::dialogs::Confirm;
use crate::islands::toast;

fn attr(element: &Element, name: &str) -> String {
    element.get_attribute(name).unwrap_or_default()
}

fn value(element: &Element) -> String {
    field(element, "value").as_string().unwrap_or_default()
}

fn set_value(element: &Element, value: &str) {
    let _ = js_sys::Reflect::set(element, &"value".into(), &value.into());
}

fn disable(element: &Element, yes: bool) {
    set_attr(element, "disabled", yes.then_some(""));
}

fn later(ms: i32, run: impl FnOnce() + 'static) {
    let run = Closure::once_into_js(run);
    let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(run.unchecked_ref(), ms);
}

/// The key of one attempt: the same one until the app has answered it (`newIdempotencyKey`).
fn key(element: &Element) -> String {
    if let Some(key) = element.get_attribute("data-key") {
        return key;
    }
    let crypto = field(&window(), "crypto");
    let key = field(&crypto, "randomUUID")
        .dyn_into::<js_sys::Function>()
        .ok()
        .and_then(|random| random.call0(&crypto).ok()?.as_string())
        .unwrap_or_else(|| ["k-", &js_sys::Date::now().to_string(), "-", &js_sys::Math::random().to_string()].concat());
    set_attr(element, "data-key", Some(&key));
    key
}

fn whole(element: &Element) -> Option<i64> {
    value(element).trim().parse().ok()
}

fn ready(form: &Element) -> bool {
    let filled = all::<Element>(form, "[name][required]:not(:disabled)").iter().all(|f| !value(f).trim().is_empty());
    filled && form.dyn_ref::<HtmlFormElement>().is_some_and(HtmlFormElement::check_validity)
}

/// What the form or the button says, as the body of its request.
fn said(element: &Element) -> Map<String, Value> {
    let mut body = element
        .get_attribute("data-body")
        .and_then(|text| serde_json::from_str::<Map<String, Value>>(&text).ok())
        .unwrap_or_default();
    for entry in all::<Element>(element, "[name]:not(:disabled)") {
        let text = value(&entry).trim().to_owned();
        if text.is_empty() {
            continue;
        }
        let sent = if entry.has_attribute("data-int") {
            text.parse::<i64>().map_or(Value::Null, Value::from)
        } else if entry.has_attribute("data-iso") {
            let at = js_sys::Date::new(&text.as_str().into());
            if at.get_time().is_nan() { Value::Null } else { String::from(at.to_iso_string()).into() }
        } else {
            text.into()
        };
        body.insert(attr(&entry, "name"), sent);
    }
    body
}

/// Times in the reader's own zone.
fn times(root: &Element) {
    let options = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&options, &"dateStyle".into(), &"medium".into());
    let _ = js_sys::Reflect::set(&options, &"timeStyle".into(), &"short".into());
    for time in all::<Element>(root, "time[data-when]") {
        let at = js_sys::Date::new(&attr(&time, "datetime").into());
        if !at.get_time().is_nan() {
            time.set_text_content(Some(&String::from(at.to_locale_string(Locale::current().code, &options))));
        }
    }
}

/// What depends on what has been typed: which fields a kind shows, what can be sent and what it says it costs.
fn sync(root: &Element) {
    for kind in all::<Element>(root, "select[data-kind]") {
        let Some(form) = kind.closest("form").ok().flatten() else { continue };
        let chosen = value(&kind);
        for block in all::<Element>(&form, "[data-for]") {
            let shown = attr(&block, "data-for") == chosen;
            set_attr(&block, "hidden", (!shown).then_some(""));
            for entry in all::<Element>(&block, "input, select, textarea") {
                disable(&entry, !shown);
            }
        }
    }
    for form in all::<Element>(root, "form[data-send]") {
        let Some(submit) = find::<Element>(&form, "button[type=submit]") else { continue };
        disable(&submit, !ready(&form));
        if let Some(priced) = submit.get_attribute("data-priced") {
            let price = find::<Element>(&form, "[data-picker] [data-price]")
                .map(|p| attr(&p, "data-price"))
                .or_else(|| find::<Element>(&form, "input[name=coins]").and_then(|c| whole(&c)).map(|n| n.to_string()));
            let plain = submit.get_attribute("data-plain").unwrap_or_else(|| {
                let text = submit.text_content().unwrap_or_default();
                set_attr(&submit, "data-plain", Some(&text));
                text
            });
            let label = price.map_or(plain, |n| priced.replace("{{n}}", &n));
            submit.set_text_content(Some(&label));
        }
    }
    for button in all::<Element>(root, "button[data-from]") {
        let name = ["[name=", &attr(&button, "data-from"), "]"].concat();
        let typed =
            button.closest("form").ok().flatten().and_then(|f| find::<Element>(&f, &name)).and_then(|f| whole(&f));
        let most = attr(&button, "data-most").parse::<i64>().unwrap_or(0);
        disable(&button, !typed.is_some_and(|n| n >= 1 && n <= most));
    }
}

/// Reads the page's part again and puts it where the old one was.
async fn reread(root: Element) {
    let path = attr(&root, "data-part");
    if let Ok(html) = api::part(&path).await {
        root.set_inner_html(&html);
        sync(&root);
        times(&root);
    }
}

async fn send(root: Element, element: Element) {
    if let Some(title) = element.get_attribute("data-confirm") {
        let question = Confirm {
            title,
            description: element.get_attribute("data-confirm-desc"),
            confirm_label: element.get_attribute("data-confirm-label"),
            danger: element.has_attribute("data-danger"),
            ..Confirm::default()
        };
        let Ok(answer) = lazy::confirm(question).await else { return };
        if !answer.await {
            return;
        }
    }
    // One write at a time: a second press while the first is out says nothing.
    if root.has_attribute("data-busy") {
        return;
    }
    set_attr(&root, "data-busy", Some(""));
    set_attr(&element, "aria-busy", Some("true"));

    let method = attr(&element, "data-method");
    let path = attr(&element, "data-send");
    let mut body = said(&element);
    if let Some(from) = element.get_attribute("data-from")
        && let Some(form) = element.closest("form").ok().flatten()
        && let Some(typed) = find::<Element>(&form, &["[name=", &from, "]"].concat()).and_then(|f| whole(&f))
    {
        body.insert(from, typed.into());
    }
    // One request for each thing to claim, one after another; the first refusal ends the run.
    let bodies = element.get_attribute("data-bodies").and_then(|text| serde_json::from_str::<Vec<Value>>(&text).ok());
    let mut all_bodies: Vec<Value> = bodies.unwrap_or_else(|| vec![Value::Object(body)]);
    let last = all_bodies.pop().unwrap_or_default();
    let has_body = |body: &Value| method != "DELETE" && body.as_object().is_some_and(|o| !o.is_empty());
    for body in all_bodies {
        let text = has_body(&body).then(|| JsValue::from_str(&body.to_string()));
        let headers = [("content-type", "application/json")];
        match api::raw(&method, &path, text, &headers, Some(15_000)).await {
            Ok(answer) if answer.ok() => {}
            _ => break,
        }
    }
    let body = has_body(&last).then(|| JsValue::from_str(&last.to_string()));
    let key = element.has_attribute("data-idem").then(|| key(&element));
    let mut headers = vec![("content-type", "application/json")];
    if let Some(key) = &key {
        headers.push(("idempotency-key", key));
    }
    let answer = api::raw(&method, &path, body, &headers, Some(15_000)).await;
    let _ = root.remove_attribute("data-busy");
    let _ = element.remove_attribute("aria-busy");

    match answer {
        Ok(answer) if answer.ok() => {
            let _ = element.remove_attribute("data-key");
            let flagged = element.get_attribute("data-flag").is_some_and(|flag| answer.body[&flag] == json!(true));
            if let Some(words) = element.get_attribute(if flagged { "data-flag-ok" } else { "data-ok" }) {
                toast::success(words);
            }
            if element.has_attribute("data-spin") {
                set_attr(&root, "data-spun", Some(""));
            }
            reread(root).await;
        }
        answer => {
            // An answer, whatever it says, ends the attempt. Silence does not: the next press asks with the same key.
            if answer.is_ok() {
                let _ = element.remove_attribute("data-key");
            }
            let heard = answer.map(|a| a.body).unwrap_or_default();
            let codes: Value = serde_json::from_str(&attr(&element, "data-codes")).unwrap_or_default();
            let words = heard["code"].as_str();
            let error = heard["error"].as_str();
            let message = codes[words.unwrap_or_default()]
                .as_str()
                .or_else(|| codes[error.unwrap_or_default()].as_str())
                .map(str::to_owned)
                .or_else(|| words.and(error).map(str::to_owned))
                .or_else(|| element.get_attribute("data-fail"))
                .or_else(|| error.map(str::to_owned));
            if let Some(message) = message {
                let remaining = heard["remaining"].as_i64().map(|n| n.to_string()).unwrap_or_default();
                toast::error(message.replace("{{remaining}}", &remaining));
            }
            if element.has_attribute("data-reread") {
                reread(root).await;
            }
        }
    }
}

/// The store's items whose name has what was typed, a quarter of a second after the last key.
fn search(picker: Element, input: Element) {
    let typed = value(&input).trim().to_owned();
    set_attr(&picker, "data-asked", Some(&typed));
    let Some(found) = find::<Element>(&picker, ".lg-found") else { return };
    if typed.chars().count() < 2 {
        found.set_inner_html("");
        return;
    }
    later(250, move || {
        if attr(&picker, "data-asked") != typed {
            return;
        }
        wasm_bindgen_futures::spawn_local(async move {
            let asked = String::from(js_sys::encode_uri_component(&typed));
            let path = ["/api/shop/search?mode=", &attr(&picker, "data-picker"), "&q=", &asked].concat();
            let Ok(answer) = api::get::<Value>(&path).await else { return };
            if attr(&picker, "data-asked") != typed {
                return;
            }
            let rows: String = answer["items"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|item| {
                    let price = item["price"].as_i64().unwrap_or_default().to_string();
                    let name = esc(item["name"].as_str().unwrap_or_default());
                    let id = esc(item["id"].as_str().unwrap_or_default());
                    [
                        r#"<li><button type="button" data-pick=""#,
                        &id,
                        r#"" data-price=""#,
                        &price,
                        r#""><span dir="auto">"#,
                        &name,
                        "</span><bdi>",
                        &price,
                        "</bdi></button></li>",
                    ]
                    .concat()
                })
                .collect();
            let none = ["<li>", &esc(&attr(&picker, "data-none")), "</li>"].concat();
            found.set_inner_html(if rows.is_empty() { &none } else { &rows });
        });
    });
}

fn pick(picker: &Element, chosen: Option<&Element>) {
    let (Some(input), Some(held), Some(picked), Some(found)) = (
        find::<Element>(picker, "input[type=search]"),
        find::<Element>(picker, "input[name=itemId]"),
        find::<Element>(picker, ".lg-picked"),
        find::<Element>(picker, ".lg-found"),
    ) else {
        return;
    };
    set_value(&held, &chosen.map(|c| attr(c, "data-pick")).unwrap_or_default());
    if let Some(words) = find::<Element>(&picked, "span") {
        words.set_text_content(chosen.and_then(|c| c.text_content()).as_deref());
        if let Some(chosen) = chosen {
            let name = chosen.first_element_child().and_then(|n| n.text_content()).unwrap_or_default();
            words.set_text_content(Some(&[&name, " · ", &attr(chosen, "data-price")].concat()));
        }
        set_attr(&words, "data-price", chosen.map(|c| attr(c, "data-price")).as_deref());
    }
    set_attr(&picked, "hidden", chosen.is_none().then_some(""));
    set_attr(&input, "hidden", chosen.is_some().then_some(""));
    set_value(&input, "");
    found.set_inner_html("");
}

/// `next` as a `datetime-local` wants it: the reader's own wall clock.
fn local(next: &str) -> String {
    let at = js_sys::Date::new(&next.into());
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}",
        at.get_full_year(),
        at.get_month() + 1,
        at.get_date(),
        at.get_hours(),
        at.get_minutes()
    )
}

fn birthday(root: Element, button: Element) {
    let Some(form) = button.closest("form").ok().flatten() else { return };
    let handle = find::<Element>(&form, "[name=recipient]").map(|r| value(&r).trim().to_owned()).unwrap_or_default();
    if handle.is_empty() {
        return;
    }
    let name = ["[name=", &attr(&button, "data-birthday"), "]"].concat();
    wasm_bindgen_futures::spawn_local(async move {
        let path = ["/api/birthday/next?handle=", &String::from(js_sys::encode_uri_component(&handle))].concat();
        match api::get::<Value>(&path).await {
            Ok(answer) if answer["next"].is_string() => {
                if let Some(when) = find::<Element>(&form, &name) {
                    set_value(&when, &local(answer["next"].as_str().unwrap_or_default()));
                    sync(&root);
                }
            }
            _ => {
                toast::error(attr(&button, "data-fail"));
            }
        }
    });
}

/// Lights the week's days one after another.
fn play(root: Element, button: Element) {
    let plain = button.get_attribute("data-plain").unwrap_or_else(|| {
        let text = button.text_content().unwrap_or_default();
        set_attr(&button, "data-plain", Some(&text));
        text
    });
    if root.has_attribute("data-day-lit") {
        let _ = root.remove_attribute("data-day-lit");
        button.set_text_content(Some(&plain));
        return;
    }
    button.set_text_content(button.get_attribute("data-stop").as_deref());
    step(root, button, plain, 0);
}

fn step(root: Element, button: Element, plain: String, day: u8) {
    if day == 7 {
        let _ = root.remove_attribute("data-day-lit");
        button.set_text_content(Some(&plain));
        return;
    }
    set_attr(&root, "data-day-lit", Some(&day.to_string()));
    later(900, move || {
        // A press on Stop, or a page read again, ends it.
        if root.get_attribute("data-day-lit") == Some(day.to_string()) {
            step(root, button, plain, day + 1);
        }
    });
}

fn clicked(root: &Element, event: &Event) {
    let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    let closest = |selector: &str| target.closest(selector).ok().flatten();
    if let Some(chosen) = closest("[data-pick]")
        && let Some(picker) = chosen.closest("[data-picker]").ok().flatten()
    {
        pick(&picker, Some(&chosen));
        sync(root);
    } else if let Some(button) = closest("[data-unpick]")
        && let Some(picker) = button.closest("[data-picker]").ok().flatten()
    {
        pick(&picker, None);
        sync(root);
    } else if let Some(chip) = closest("[data-fill]") {
        let name = ["[name=", &attr(&chip, "data-fill"), "]"].concat();
        if let Some(input) = chip.closest("form").ok().flatten().and_then(|f| find::<Element>(&f, &name)) {
            set_value(&input, &attr(&chip, "data-value"));
            sync(root);
        }
    } else if let Some(button) = closest("[data-play]") {
        play(root.clone(), button);
    } else if let Some(button) = closest("[data-birthday]") {
        birthday(root.clone(), button);
    } else if let Some(button) = closest("button[data-send]")
        && button.dyn_ref::<HtmlButtonElement>().is_some_and(|b| !b.disabled())
    {
        wasm_bindgen_futures::spawn_local(send(root.clone(), button));
    }
}

pub fn attach() {
    let Some(root) = document().query_selector("[data-ledger]").ok().flatten() else { return };
    let at = root.clone();
    listen(&root, "click", false, move |event| clicked(&at, &event));
    let at = root.clone();
    listen(&root, "submit", false, move |event| {
        let Some(form) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        // The comparison's field is a plain form that goes to its page.
        if !form.has_attribute("data-send") {
            return;
        }
        event.prevent_default();
        if ready(&form) {
            wasm_bindgen_futures::spawn_local(send(at.clone(), form));
        }
    });
    let at = root.clone();
    listen(&root, "input", false, move |event| {
        let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if target.matches("[data-picker] input[type=search]").unwrap_or(false)
            && let Some(picker) = target.closest("[data-picker]").ok().flatten()
        {
            search(picker, target);
        }
        sync(&at);
    });
    let at = root.clone();
    listen(&root, "change", false, move |event| {
        let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if let Some(to) = target.get_attribute("data-go") {
            super::stay::go(&[to, value(&target)].concat());
        }
        sync(&at);
    });
    sync(&root);
    times(&root);
}
