//! The bulk cleanup of /trash (`BulkCleanupPanel.tsx`): the filter's fields, the count shown first, and the run.

use leptos::task::spawn_local;
use serde_json::{Map, Value, json};
use web_sys::{Element, HtmlButtonElement, HtmlFormElement, HtmlInputElement, HtmlSelectElement};

use super::api::{self, ApiError};
use super::dom::{all, find, set_attr};
use crate::calc::html::esc;
use crate::islands::dialogs::{Confirm, confirm};
use crate::islands::toast;

fn kind(form: &Element) -> Option<HtmlSelectElement> {
    find(form, "select[name=kind]")
}

/// Another kind, or another filter: what was counted no longer says what would go.
pub fn changed(form: &HtmlFormElement) {
    if let Some(out) = find::<Element>(form, "[data-bulk-out]") {
        out.set_inner_html("");
    }
    let Some(select) = kind(form) else { return };
    let chosen = select.value();
    for field in all::<Element>(form, "[data-for]") {
        let fits = field.get_attribute("data-for").unwrap_or_default().split(' ').any(|k| k == chosen);
        set_attr(&field, "hidden", (!fits).then_some(""));
    }
    if let Some(line) = find::<Element>(form, "[data-bulk-blurb]") {
        let blurb = find::<Element>(&select, "option:checked").and_then(|o| o.get_attribute("data-blurb"));
        line.set_text_content(blurb.as_deref());
    }
}

/// The filter as the fields that apply to this kind have it.
fn filter(form: &Element) -> Value {
    let mut filter = Map::new();
    for input in all::<HtmlInputElement>(form, "[data-for]:not([hidden]) input") {
        let (name, value) = (input.name(), input.value());
        let value = value.trim();
        let held = match name.as_str() {
            "onlyReplies" => input.checked().then_some(json!(true)),
            _ if value.is_empty() => None,
            "olderThanDays" | "maxLikes" => value.parse::<i64>().ok().map(|n| json!(n)),
            "before" => Some(json!([value, "T00:00:00.000Z"].concat())),
            _ => Some(json!(value)),
        };
        if let Some(held) = held {
            filter.insert(name, held);
        }
    }
    Value::Object(filter)
}

fn word(words: &Value, name: &str) -> String {
    words[name].as_str().unwrap_or_default().to_owned()
}

fn failed(error: ApiError, otherwise: String) {
    toast::error(error.message.filter(|_| error.status > 0).unwrap_or(otherwise));
}

/// The count and ten examples, then the question and the run. `after` draws the page again.
pub fn preview<F: Future<Output = ()> + 'static>(form: HtmlFormElement, after: impl Fn() -> F + 'static) {
    let Some(button) = find::<HtmlButtonElement>(&form, "button[type=submit]") else { return };
    let (Some(select), Some(out)) = (kind(&form), find::<Element>(&form, "[data-bulk-out]")) else { return };
    if button.disabled() {
        return;
    }
    button.set_disabled(true);
    let words: Value = form.get_attribute("data-bulk").and_then(|w| serde_json::from_str(&w).ok()).unwrap_or_default();
    let unit =
        find::<Element>(&select, "option:checked").and_then(|o| o.get_attribute("data-unit")).unwrap_or_default();
    let asked = json!({ "kind": select.value(), "filter": filter(&form) });
    spawn_local(async move {
        let found = api::send::<Value>("POST", "/api/bulk/preview", &asked).await;
        button.set_disabled(false);
        let found = match found {
            Ok(found) => found,
            Err(error) => return failed(error, word(&words, "previewFailed")),
        };
        let total = found["total"].as_u64().unwrap_or(0);
        let told = |key: &str| word(&words, key).replace("%n", &total.to_string()).replace("%u", &unit);
        let mut html = ["<p class=\"desk-note\"><b>", &esc(&told("count")), "</b></p>"].concat();
        let dropped: Vec<&str> =
            found["dropped"].as_array().map(|d| d.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
        if !dropped.is_empty() {
            let line = word(&words, "ignored").replace("%s", &dropped.join(", "));
            html += &["<p class=\"desk-note\">", &esc(&line), "</p>"].concat();
        }
        let sample = found["sample"].as_array().cloned().unwrap_or_default();
        if !sample.is_empty() {
            html += "<ul class=\"desk-list\">";
            for row in &sample {
                let part = |name: &str| esc(row[name].as_str().unwrap_or_default());
                html += &[
                    "<li class=\"desk-item\"><span class=\"desk-item__text\" dir=\"auto\">",
                    &part("label"),
                    "</span><span class=\"desk-item__meta\">",
                    &part("detail"),
                    "</span></li>",
                ]
                .concat();
            }
            html += "</ul>";
        }
        if total > 0 {
            html += &[
                "<p class=\"desk-item\"><button type=\"button\" class=\"",
                crate::ui::button::DANGER,
                "\" data-bulk-run=\"\" data-key=\"bulk-run\">",
                &esc(&word(&words, "run")),
                "</button></p>",
            ]
            .concat();
        }
        out.set_inner_html(&html);
        let Some(run) = find::<HtmlButtonElement>(&out, "[data-bulk-run]") else { return };
        let title = told("ask");
        let blurb = find::<Element>(&form, "[data-bulk-blurb]").and_then(|b| b.text_content());
        let held = run.clone();
        super::listen(&run, "click", false, move |_| {
            if held.disabled() {
                return;
            }
            held.set_disabled(true);
            let (run, title, blurb, words, mut asked) =
                (held.clone(), title.clone(), blurb.clone(), words.clone(), asked.clone());
            let again = after();
            spawn_local(async move {
                let agreed = confirm(Confirm {
                    title,
                    description: blurb,
                    confirm_label: Some(word(&words, "ok")),
                    cancel_label: None,
                    danger: true,
                })
                .await;
                if !agreed {
                    run.set_disabled(false);
                    return;
                }
                asked["confirmedTotal"] = json!(total);
                match api::send::<Value>("POST", "/api/bulk", &asked).await {
                    Ok(_) => {
                        toast::success(word(&words, "started"));
                        again.await;
                    }
                    Err(error) => {
                        failed(error, word(&words, "startFailed"));
                        // The count may have changed: it is taken again before another run.
                        if let Ok(Some(out)) = run.closest("[data-bulk-out]") {
                            out.set_inner_html("");
                        }
                    }
                }
            });
        });
    });
}
