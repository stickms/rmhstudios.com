//! What a few admin pages do that the desk's script cannot (`pages/admin/ops.rs`, `medschools.rs`): the studio sample
//! is uploaded and then named, the balance chart says the hour under the pointer, and a captured profile is read when
//! its button is pressed and at no other time.

use leptos::task::spawn_local;
use serde_json::{Value, json};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, FormData, HtmlFormElement, HtmlInputElement, HtmlTextAreaElement};

use super::dom::{self, all, esc, find, set_attr};
use super::{api, document, listen, page_locale};
use crate::address::segment;
use crate::islands::toast;

pub fn attach() {
    let Ok(Some(desk)) = document().query_selector("[data-desk]") else { return };
    studio_dates(&desk);
    let heard = desk.clone();
    listen(&desk, "input", false, move |_| ready(&heard));
    let heard = desk.clone();
    listen(&desk, "change", false, move |_| ready(&heard));
    listen(&desk, "submit", false, move |event| {
        let Some(form) = event.target().and_then(|t| t.dyn_into::<HtmlFormElement>().ok()) else { return };
        if form.get_attribute("data-dk-more").as_deref() == Some("studio") {
            event.prevent_default();
            start_challenge(form);
        }
    });
    let heard = desk.clone();
    listen(&desk, "click", false, move |event| {
        let Some(at) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if let Some(button) = at.closest("[data-profile]").ok().flatten() {
            profile(&heard, button);
        }
    });
    listen(&desk, "pointermove", false, move |event| {
        let Some(mark) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        let Some(at) = mark.get_attribute("data-at") else { return };
        let Some(figure) = mark.closest("figure").ok().flatten() else { return };
        if let Some(out) = find::<Element>(&figure, "[data-readout]") {
            let value = mark.get_attribute("data-said").unwrap_or_default();
            out.set_text_content(Some(&[said(&at, true), value].join(" · ")));
        }
    });
}

/// A moment where the reader is.
fn said(at: &str, hour: bool) -> String {
    let date = js_sys::Date::new(&JsValue::from_str(at));
    if date.get_time().is_nan() {
        return at.to_owned();
    }
    let options = js_sys::Object::new();
    let mut parts = vec![("month", "short"), ("day", "numeric")];
    if hour {
        parts.push(("hour", "numeric"));
    }
    for (key, value) in parts {
        let _ = js_sys::Reflect::set(&options, &key.into(), &value.into());
    }
    date.to_locale_string(page_locale().code, &options).into()
}

// ── The studio sample ──

/// Opens now, submissions close in five days, voting in seven: in the reader's own clock, which the server lacks.
fn studio_dates(desk: &Element) {
    for field in all::<HtmlInputElement>(desk, "input[data-days]") {
        if !field.value().is_empty() {
            continue;
        }
        let days: f64 = field.get_attribute("data-days").and_then(|d| d.parse().ok()).unwrap_or(0.0);
        let at = js_sys::Date::now() + days * 86_400_000.0;
        let offset = js_sys::Date::new(&JsValue::from_f64(at)).get_timezone_offset() * 60_000.0;
        let iso: String = js_sys::Date::new(&JsValue::from_f64(at - offset)).to_iso_string().into();
        field.set_value(iso.get(..16).unwrap_or_default());
    }
}

fn value(form: &Element, name: &str) -> String {
    let selector = ["[name=", name, "]"].concat();
    let Some(field) = find::<Element>(form, &selector) else { return String::new() };
    match field.dyn_ref::<HtmlTextAreaElement>() {
        Some(area) => area.value(),
        None => field.dyn_ref::<HtmlInputElement>().map(HtmlInputElement::value).unwrap_or_default(),
    }
}

/// The button waits for a title and a sample.
fn ready(desk: &Element) {
    let Some(form) = find::<Element>(desk, "[data-dk-more=studio]") else { return };
    let Some(button) = find::<Element>(&form, "button[type=submit]") else { return };
    let off =
        form.has_attribute("data-busy") || value(&form, "title").trim().is_empty() || value(&form, "audio").is_empty();
    set_attr(&button, "disabled", off.then_some(""));
}

fn start_challenge(form: HtmlFormElement) {
    let element: Element = form.clone().into();
    let file = find::<HtmlInputElement>(&element, "input[type=file]").and_then(|i| i.files()).and_then(|f| f.get(0));
    let Some(file) = file else { return };
    if element.has_attribute("data-busy") {
        return;
    }
    let attr = |name: &str| element.get_attribute(name).unwrap_or_default();
    let (done, failed, unsent) = (attr("data-said"), attr("data-failed"), attr("data-upload-failed"));
    let Ok(body) = FormData::new() else { return };
    let _ = body.append_with_blob("audio", &file);
    let title = value(&element, "title");
    let brief = value(&element, "brief");
    let time = |name: &str| {
        let date = js_sys::Date::new(&JsValue::from_str(&value(&element, name)));
        (!date.get_time().is_nan()).then(|| String::from(date.to_iso_string()))
    };
    let (Some(starts), Some(ends), Some(voting)) = (time("startsAt"), time("endsAt"), time("votingEndsAt")) else {
        toast::error(failed);
        return;
    };
    let name: String = file.name().chars().take(120).collect();
    let _ = element.set_attribute("data-busy", "");
    if let Some(desk) = document().query_selector("[data-desk]").ok().flatten() {
        ready(&desk);
    }
    spawn_local(async move {
        let outcome = async {
            let upload = "/api/admin/studio-challenges/upload";
            let answer = api::raw("POST", upload, Some(body.into()), &[], None).await.map_err(|_| unsent.clone())?;
            let key = answer.body["key"].as_str().filter(|_| answer.ok());
            let Some(key) = key else {
                return Err(answer.body["error"].as_str().map_or_else(|| unsent.clone(), str::to_owned));
            };
            let sent = json!({
                "title": title, "brief": brief, "sampleKey": key, "sampleName": name,
                "startsAt": starts, "endsAt": ends, "votingEndsAt": voting,
            });
            api::send::<Value>("POST", "/api/admin/studio-challenges", &sent)
                .await
                .map_err(|e| e.message.unwrap_or_else(|| failed.clone()))?;
            Ok::<_, String>(())
        }
        .await;
        let _ = element.remove_attribute("data-busy");
        match outcome {
            Ok(()) => {
                toast::success(done);
                for field in all::<HtmlInputElement>(&element, "input:not([data-days])") {
                    field.set_value("");
                }
                for field in all::<HtmlTextAreaElement>(&element, "textarea") {
                    field.set_value("");
                }
                if let Some(button) = find::<Element>(&element, "button[type=submit]") {
                    set_attr(&button, "disabled", Some(""));
                }
            }
            Err(said) => {
                toast::error(said);
                if let Some(desk) = document().query_selector("[data-desk]").ok().flatten() {
                    ready(&desk);
                }
            }
        }
    });
}

// ── A captured profile ──

fn profile(desk: &Element, button: Element) {
    let Some(host) = find::<Element>(desk, "[data-dk-more=profiles]") else { return };
    let Some(out) = find::<Element>(&host, "[data-profile-open]") else { return };
    let words = {
        let host = host.clone();
        move |key: &str| host.get_attribute(&["data-", key].concat()).unwrap_or_default()
    };
    let hash = button.get_attribute("data-profile").unwrap_or_default();
    let shut = button.get_attribute("aria-expanded").as_deref() == Some("true");
    for other in all::<Element>(&host, "[data-profile]") {
        set_attr(&other, "aria-expanded", Some("false"));
        other.set_text_content(Some(&words("open")));
    }
    if shut {
        out.set_inner_html("");
        return;
    }
    set_attr(&button, "aria-expanded", Some("true"));
    button.set_text_content(Some(&words("close")));
    let title = ["<h2 class=\"ax-mono\">", &esc(&hash), "</h2>"].concat();
    let note = |line: String| ["<p class=\"dk-note\" role=\"status\">", &esc(&line), "</p>"].concat();
    out.set_inner_html(&["<section class=\"ax-open\">", &title, &note(words("loading")), "</section>"].concat());
    spawn_local(async move {
        let path = ["/api/admin/medschools/person-profiles/", &segment(&hash)].concat();
        let answer = api::get::<Value>(&path).await;
        // Closed, or another opened, while it was read.
        if button.get_attribute("aria-expanded").as_deref() != Some("true") {
            return;
        }
        let body = match answer {
            Ok(of) => facts(&of, &words),
            Err(_) => note(words("failed")),
        };
        out.set_inner_html(&["<section class=\"ax-open\" tabindex=\"-1\">", &title, &body, "</section>"].concat());
        if let Some(section) = find::<Element>(&out, "section") {
            dom::focus(section.unchecked_ref());
        }
    });
}

fn facts(of: &Value, words: &impl Fn(&str) -> String) -> String {
    let plain = |v: &Value| match v {
        Value::Null => "-".to_owned(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    let day = |v: &Value| v.as_str().and_then(|s| s.get(..10)).unwrap_or_default().to_owned();
    let mut html = String::from("<dl class=\"ax-facts\">");
    for (key, value) in [("gpa", plain(&of["gpa"])), ("mcat", plain(&of["mcat"])), ("fetched", day(&of["fetchedAt"]))] {
        html.extend(["<dt>", &esc(&words(key)), "</dt><dd>", &esc(&value), "</dd>"]);
    }
    html.extend(["</dl><h3>", &esc(&words("events")), "</h3><ul class=\"dk-rows\">"]);
    for event in of["events"].as_array().into_iter().flatten() {
        let meta = [plain(&event["eventType"]), day(&event["occurredAt"])].join(" · ");
        html.extend([
            "<li><span class=\"dk-rows__what\">",
            &esc(&plain(&event["schoolSlug"])),
            "</span><span class=\"dk-note\">",
            &esc(&meta),
            "</span></li>",
        ]);
    }
    let stored = serde_json::to_string_pretty(&of["profile"]).unwrap_or_default();
    html.extend(["</ul><h3>", &esc(&words("stored")), "</h3><pre class=\"dk-pre\">", &esc(&stored), "</pre>"]);
    html
}
