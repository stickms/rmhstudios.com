//! /admin/lookup in the browser (`pages/admin/lookup.rs`): sends what was pasted by `POST` and draws what came back.
//! One handle, id or link is written to the address to be shared; an e-mail address or a list never is.

use std::cell::RefCell;
use std::rc::Rc;

use leptos::task::spawn_local;
use serde_json::{Value, json};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, HtmlTextAreaElement};

use super::dom::find;
use super::{api, document, listen, window};
use crate::calc::html::esc;
use crate::islands::dialogs::copy_fallback;
use crate::islands::toast;

const MOST: usize = 50;

pub fn attach() {
    let Ok(Some(desk)) = document().query_selector("[data-desk]") else { return };
    let Some(form) = find::<Element>(&desk, "form[data-batch]") else { return };
    let Some(area) = find::<HtmlTextAreaElement>(&form, "textarea") else { return };
    let words: Rc<Value> =
        Rc::new(serde_json::from_str(&form.get_attribute("data-words").unwrap_or_default()).unwrap_or_default());
    // What "Copy results" puts on the clipboard.
    let table = Rc::new(RefCell::new(String::new()));

    let handed = window().session_storage().ok().flatten().and_then(|store| {
        let held = store.get_item("rmh:lookup").ok().flatten();
        let _ = store.remove_item("rmh:lookup");
        held
    });
    let search = window().location().search().unwrap_or_default();
    let q = web_sys::UrlSearchParams::new_with_str(&search).ok().and_then(|p| p.get("q"));
    let asked = q.filter(|q| !q.trim().is_empty());
    let old_email = asked.as_deref().is_some_and(is_email);
    if old_email {
        // An old link that carries an address: fill the box with it once and take it out of the history.
        forget_query();
        area.set_value(asked.as_deref().unwrap_or_default());
    } else if let Some(handed) = handed {
        area.set_value(&items(&handed).join("\n"));
        run(&desk, &items(&handed), &words, &table);
    } else if let Some(q) = asked {
        area.set_value(&q);
        run(&desk, &items(&q), &words, &table);
    }
    count(&desk, &area, &words);

    let (heard, said, listed) = (desk.clone(), words.clone(), table.clone());
    listen(&desk, "submit", false, move |event: Event| {
        let Some(form) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if !form.has_attribute("data-batch") {
            return;
        }
        event.prevent_default();
        let Some(area) = find::<HtmlTextAreaElement>(&form, "textarea") else { return };
        let items = items(&area.value());
        if items.is_empty() || items.len() > MOST {
            return;
        }
        if items.len() == 1 && !is_email(&items[0]) {
            let asked: String = js_sys::encode_uri_component(&items[0]).into();
            let path = window().location().pathname().unwrap_or_default();
            if let Ok(history) = window().history() {
                let _ = history.replace_state_with_url(
                    &history.state().unwrap_or(JsValue::NULL),
                    "",
                    Some(&[path.as_str(), "?q=", &asked].concat()),
                );
            }
        } else {
            forget_query();
        }
        run(&heard, &items, &said, &listed);
    });
    let (heard, said) = (desk.clone(), words.clone());
    listen(&desk, "input", false, move |event: Event| {
        let area = event.target().and_then(|t| t.dyn_into::<HtmlTextAreaElement>().ok());
        if let Some(area) = area.filter(|a| a.closest("form[data-batch]").ok().flatten().is_some()) {
            count(&heard, &area, &said);
        }
    });
    listen(&desk, "click", false, move |event: Event| {
        let Some(at) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if at.closest("[data-batch-copy]").ok().flatten().is_none() {
            return;
        }
        let text = table.borrow().clone();
        let title = word(&words, "copyTitle");
        let copied = word(&words, "copied");
        spawn_local(async move {
            let writing = window().navigator().clipboard().write_text(&text);
            match wasm_bindgen_futures::JsFuture::from(writing).await {
                Ok(_) => {
                    toast::success(copied);
                }
                Err(_) => copy_fallback(&title, &text),
            }
        });
    });
}

fn forget_query() {
    let path = window().location().pathname().unwrap_or_default();
    if let Ok(history) = window().history() {
        let _ = history.replace_state_with_url(&history.state().unwrap_or(JsValue::NULL), "", Some(&path));
    }
}

fn is_email(text: &str) -> bool {
    text.find('@').is_some_and(|at| at > 0) && !text.contains('/')
}

/// As `splitLookupInput`: spaces, commas and lines apart, each once.
fn items(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for item in text.split(|c: char| c.is_whitespace() || c == ',') {
        if !item.is_empty() && !out.iter().any(|had| had == item) {
            out.push(item.to_owned());
        }
    }
    out
}

fn word(words: &Value, key: &str) -> String {
    words[key].as_str().unwrap_or_default().to_owned()
}

fn counted(words: &Value, key: &str, n: usize) -> String {
    let one = [key, "_one"].concat();
    let text = if n == 1 && !words[&one].is_null() { word(words, &one) } else { word(words, key) };
    text.replace("{{count}}", &n.to_string())
}

fn count(desk: &Element, area: &HtmlTextAreaElement, words: &Value) {
    let n = items(&area.value()).len();
    if let Some(said) = find::<Element>(desk, "[data-batch-count]") {
        let text = if n > MOST { word(words, "tooMany") } else { counted(words, "items", n) };
        said.set_text_content(Some(&text));
    }
}

fn run(desk: &Element, items: &[String], words: &Rc<Value>, table: &Rc<RefCell<String>>) {
    if items.is_empty() || items.len() > MOST {
        return;
    }
    let Some(out) = find::<Element>(desk, "[data-batch-out]") else { return };
    out.set_inner_html(&["<p class=\"dk-empty\">", &esc(&word(words, "loading")), "</p>"].concat());
    let body = json!({ "items": items }).to_string();
    let (words, table) = (words.clone(), table.clone());
    spawn_local(async move {
        let headers = [("content-type", "application/json")];
        let answer =
            api::raw("POST", "/api/admin/lookup", Some(JsValue::from_str(&body)), &headers, Some(30_000)).await;
        let groups = answer.ok().filter(api::Raw::ok).and_then(|a| a.body["groups"].as_array().cloned());
        let Some(groups) = groups else {
            out.set_inner_html(
                &[
                    "<p class=\"dk-empty\" role=\"alert\"><b>",
                    &esc(&word(&words, "failed")),
                    "</b> ",
                    &esc(&word(&words, "failedAbout")),
                    "</p>",
                ]
                .concat(),
            );
            return;
        };
        *table.borrow_mut() = as_text(&groups);
        out.set_inner_html(&draw(&groups, &words));
        super::ago::tell();
    });
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or_default()
}

fn as_text(groups: &[Value]) -> String {
    let origin = window().location().origin().unwrap_or_default();
    let mut lines = Vec::new();
    for group in groups {
        let results = group["results"].as_array().map(Vec::as_slice).unwrap_or_default();
        if results.is_empty() {
            lines.push([text(group, "input"), text(group, "outcome"), "", ""].join("\t"));
        }
        for r in results {
            let states: Vec<&str> = r["states"].as_array().into_iter().flatten().map(|s| text(s, "state")).collect();
            let public = r["publicPath"].as_str().map(|p| [origin.as_str(), p].concat()).unwrap_or_default();
            lines.push([text(group, "input"), text(r, "kind"), &states.join(" "), &public].join("\t"));
        }
    }
    lines.join("\n")
}

fn link(to: &str, said: &str) -> String {
    ["<a class=\"dk-btn\" href=\"", &esc(to), "\">", &esc(said), "</a>"].concat()
}

fn query(path: &str, pairs: &[(&str, &str)]) -> String {
    let pairs: Vec<(&str, Option<&str>)> = pairs.iter().map(|(n, v)| (*n, (!v.is_empty()).then_some(*v))).collect();
    crate::address::href(path, &pairs)
}

fn tool(tool: &Value, words: &Value) -> Option<String> {
    let name = tool["tool"].as_str()?;
    let to = match name {
        "users" => {
            let q = Some(text(tool, "q")).filter(|q| !is_email(q)).unwrap_or_default();
            query("/admin/users", &[("q", q), ("open", text(tool, "open"))])
        }
        "reports" => query("/admin/reports", &[("status", text(tool, "status")), ("type", text(tool, "type"))]),
        "builds" => "/admin/user-builds".to_owned(),
        "blog" => "/admin/blog".to_owned(),
        "library" => "/admin/library".to_owned(),
        "outbox" => query("/admin/outbox", &[("topic", text(tool, "topic"))]),
        _ => return None,
    };
    Some(link(&to, &word(words, name)))
}

fn when(at: &str) -> String {
    ["<time data-ago datetime=\"", &esc(at), "\">", &esc(at.get(..10).unwrap_or(at)), "</time>"].concat()
}

fn result(r: &Value, words: &Value) -> String {
    let kind = text(r, "kind");
    let mut html =
        ["<li><div class=\"dk-rows__what\"><p class=\"dk-note\">", &esc(&word(&words["kinds"], kind))].concat();
    if let Some(at) = r["createdAt"].as_str() {
        html += &[" · ", &when(at)].concat();
    }
    html += &["</p><p><b dir=\"auto\">", &esc(text(r, "label")), "</b></p>"].concat();
    if let Some(states) = r["states"].as_array().filter(|s| !s.is_empty()) {
        html += "<p class=\"dk-line\">";
        for s in states {
            let state = text(s, "state");
            let bad = matches!(state, "banned" | "deleted" | "dead");
            html += &[
                "<span class=\"dk-badge\" data-tone=\"",
                if bad { "bad" } else { "plain" },
                "\">",
                &esc(&word(&words["states"], state)),
            ]
            .concat();
            if let Some(until) = s["until"].as_str() {
                html += &[" ", &when(until)].concat();
            }
            html += "</span>";
        }
        html += "</p>";
    }
    let id = text(r, "id");
    html += &["<p class=\"dk-note\"><code>", &esc(id), "</code></p><p class=\"dk-line\">"].concat();
    if let Some(public) = r["publicPath"].as_str() {
        html += &link(public, &word(words, "public"));
    }
    html += &tool(&r["adminTool"], words).unwrap_or_default();
    if kind == "user" {
        html += &link(&query("/admin/users", &[("open", id), ("sweep", "1")]), &word(words, "sweep"));
    }
    html += &link(&query("/admin/audit", &[("targetId", id)]), &word(words, "audit"));
    if let Some(related) = r["relatedQuery"].as_str().filter(|q| !is_email(q)) {
        html += &link(&query("/admin/lookup", &[("q", related)]), &word(words, "related"));
    }
    html + "</p></div></li>"
}

fn draw(groups: &[Value], words: &Value) -> String {
    let mut html = [
        "<p class=\"dk-line\"><b>",
        &esc(&counted(words, "count", groups.len())),
        "</b><button type=\"button\" class=\"dk-btn\" data-batch-copy>",
        &esc(&word(words, "copy")),
        "</button></p>",
    ]
    .concat();
    for group in groups {
        html +=
            &["<section class=\"dk-section\"><p class=\"dk-note\" dir=\"ltr\">", &esc(text(group, "input")), "</p>"]
                .concat();
        let results = group["results"].as_array().map(Vec::as_slice).unwrap_or_default();
        if results.is_empty() {
            let outcome = text(group, "outcome");
            let said = word(words, if words[outcome].is_null() { "not-found" } else { outcome });
            html += &["<p class=\"dk-empty\">", &esc(&said), "</p>"].concat();
        } else {
            if results.len() > 1 {
                html += &["<p class=\"dk-note\">", &esc(&counted(words, "ambiguous", results.len())), "</p>"].concat();
            }
            html += "<ul class=\"dk-rows\">";
            for r in results {
                html += &result(r, words);
            }
            html += "</ul>";
        }
        html += "</section>";
    }
    html
}
