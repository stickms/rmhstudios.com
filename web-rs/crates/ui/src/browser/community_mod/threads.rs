//! The recurring threads (`ModRecurring.tsx`, `RecurringThreadDialog.tsx`): post now, pause, delete, and the form, which
//! is the server's template.

use leptos::task::spawn_local;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, HtmlTemplateElement};

use super::{Tool, agreed, attr, disable, name_days, opened, redraw, request, set_value, show, value_of, zone};
use crate::address::segment;
use crate::browser::dom::{self, find, set_attr};
use crate::calc::community_mod::fits_post;
use crate::islands::dialog::{self, Dialog};
use crate::islands::toast;

fn failure(tool: &Tool) -> String {
    tool.live("threads").map(|live| attr(&live, "data-fail")).unwrap_or_default()
}

pub(super) fn act(tool: &Tool, row: Element, button: Element, act: &str) {
    let tool = tool.clone();
    let path = tool.api(&["/recurring/", &segment(&attr(&row, "data-id"))].concat());
    let act = act.to_owned();
    spawn_local(async move {
        if act != "pause" && !agreed(&button).await {
            return;
        }
        disable(&button, true);
        let answer = match act.as_str() {
            "now" => request("POST", &path, None).await,
            "pause" => request("PATCH", &path, Some(json!({ "active": attr(&button, "data-to") == "true" }))).await,
            _ => request("DELETE", &path, None).await,
        };
        match answer {
            Ok(_) => {
                if act == "now" {
                    toast::success(attr(&button, "data-done"));
                }
            }
            Err(refused) => {
                let words = refused.coded().map_or_else(|| failure(&tool), str::to_owned);
                toast::error(words);
                disable(&button, false);
                if act != "now" {
                    return;
                }
            }
        }
        redraw(&tool).await;
    });
}

/// The browser's own name for where it is, or UTC.
pub(super) fn browser_zone() -> String {
    zone().filter(|zone| zone_known(zone)).unwrap_or_else(|| "UTC".to_owned())
}

/// Whether `Intl` takes `zone` for a time zone (`isValidTimeZone`).
pub(super) fn zone_known(zone: &str) -> bool {
    if zone.is_empty() {
        return false;
    }
    let options = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&options, &"timeZone".into(), &zone.into());
    let construct = js_sys::Reflect::get(&js_sys::global(), &"Intl".into())
        .and_then(|intl| js_sys::Reflect::get(&intl, &"DateTimeFormat".into()))
        .ok()
        .and_then(|f| f.dyn_into::<js_sys::Function>().ok());
    construct.is_some_and(|f| js_sys::Reflect::construct(&f, &js_sys::Array::of2(&"en".into(), &options)).is_ok())
}

/// Whether `HH:MM` is a time of day.
pub(super) fn time_known(time: &str) -> bool {
    let Some((hours, minutes)) = time.split_once(':') else { return false };
    hours.len() == 2
        && minutes.len() == 2
        && hours.parse::<u8>().is_ok_and(|h| h < 24)
        && minutes.parse::<u8>().is_ok_and(|m| m < 60)
}

/// The form, for a new thread or the one of `row`.
pub(super) fn edit(tool: &Tool, row: Option<Element>) {
    let Some(template) = find::<HtmlTemplateElement>(&tool.root, "template[data-thread-form]") else { return };
    let tool = tool.clone();
    let html = template.inner_html();
    spawn_local(async move {
        let Some(dialog) = opened(dialog::SM_MD, html).await else { return };
        let content = dialog.content().clone();
        name_days(&content);
        let held =
            |name: &str, otherwise: &str| row.as_ref().map_or_else(|| otherwise.to_owned(), |row| attr(row, name));
        let zone = browser_zone();
        for (field, value) in [
            ("title", held("data-title", "")),
            ("body", held("data-body", "")),
            ("flair", held("data-flair", "")),
            ("cadence", held("data-cadence", "weekly")),
            ("weekday", held("data-weekday", "1")),
            ("day", held("data-day", "1")),
            ("time", held("data-time", "09:00")),
            ("zone", held("data-zone", &zone)),
        ] {
            if let Some(input) = find::<Element>(&content, &["[name=", field, "]"].concat()) {
                set_value(&input, &value);
            }
        }
        for name in ["new", "edit"] {
            show(&content, &["[data-for=", name, "]"].concat(), (name == "edit") == row.is_some());
        }
        cadence(&content);
        let id = row.as_ref().map(|row| attr(row, "data-id"));
        let open = dialog.clone();
        dialog.on("change", move |content, _| cadence(content));
        dialog.on("click", move |_, event: Event| {
            if dom::act(&event).as_deref() == Some("save") {
                save(&tool, &open, &template, id.clone());
            }
        });
    });
}

/// A week has a weekday, a month a day.
fn cadence(content: &Element) {
    let monthly = value_of(content, "[name=cadence]") == "monthly";
    show(content, "[data-weekly]", !monthly);
    show(content, "[data-monthly]", monthly);
}

fn save(tool: &Tool, dialog: &Dialog, words: &HtmlTemplateElement, id: Option<String>) {
    let content = dialog.content().clone();
    let Some(button) = find::<Element>(&content, "[data-act=save]") else { return };
    if button.has_attribute("disabled") {
        return;
    }
    let say = {
        let (content, words) = (content.clone(), words.clone());
        move |name: &str| {
            if let Some(line) = find::<Element>(&content, "[data-error]") {
                line.set_text_content(Some(&words.get_attribute(name).unwrap_or_default()));
                set_attr(&line, "hidden", name.is_empty().then_some(""));
            }
        }
    };
    say("");
    let field = |name: &str| value_of(&content, &["[name=", name, "]"].concat());
    let (title, text, time, zone) = (field("title"), field("body"), field("time"), field("zone"));
    if title.trim().is_empty() {
        return say("data-no-title");
    }
    if !fits_post(&title, &text) {
        return say("data-too-long");
    }
    if !time_known(&time) {
        return say("data-no-time");
    }
    if !zone_known(zone.trim()) {
        return say("data-no-zone");
    }
    let weekly = field("cadence") != "monthly";
    let flair = field("flair");
    let body = json!({
        "title": title.trim(),
        "body": text.trim(),
        "flairId": (!flair.is_empty()).then_some(flair),
        "cadence": if weekly { "weekly" } else { "monthly" },
        "weekday": weekly.then(|| field("weekday").parse::<u8>().unwrap_or(1)),
        "dayOfMonth": (!weekly).then(|| field("day").parse::<u8>().unwrap_or(1)),
        "time": time,
        "timeZone": zone.trim(),
    });
    disable(&button, true);
    let (tool, dialog, words) = (tool.clone(), dialog.clone(), words.clone());
    spawn_local(async move {
        let answer: Result<Value, _> = match &id {
            Some(id) => request("PATCH", &tool.api(&["/recurring/", &segment(id)].concat()), Some(body)).await,
            None => request("POST", &tool.api("/recurring"), Some(body)).await,
        };
        match answer {
            Ok(_) => {
                dialog.close();
                redraw(&tool).await;
            }
            Err(refused) => {
                disable(&button, false);
                let fallback = words.get_attribute("data-fail").unwrap_or_default();
                if let Some(line) = find::<Element>(&content, "[data-error]") {
                    line.set_text_content(Some(refused.coded().unwrap_or(&fallback)));
                    set_attr(&line, "hidden", None);
                }
                if refused.coded().is_none() {
                    toast::error(fallback);
                }
            }
        }
    });
}
