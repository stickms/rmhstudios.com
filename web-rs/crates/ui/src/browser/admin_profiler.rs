//! The CPU profiler of /admin/performance (`ProfilerTab.tsx`): captures a profile and saves it, or lists the functions
//! that took the time. Its words are on `[data-profiler]`, written by the server.

use leptos::task::spawn_local;
use serde_json::{Value, json};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, HtmlAnchorElement, HtmlSelectElement};

use super::dom::{all, find, number, set_attr};
use super::{api, document, listen};
use crate::calc::html::esc;
use crate::islands::toast;

pub fn attach(desk: &Element) {
    let desk = desk.clone();
    let heard = desk.clone();
    listen(&desk, "click", false, move |event| {
        let Some(at) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        let Ok(Some(button)) = at.closest("[data-profile]") else { return };
        let Some(root) = find::<Element>(&heard, "[data-profiler]") else { return };
        run(root, button.get_attribute("data-profile").is_some_and(|m| m == "summary"));
    });
}

fn run(root: Element, summary: bool) {
    if root.has_attribute("data-busy") {
        return;
    }
    let seconds = find::<HtmlSelectElement>(&root, "[data-profile-seconds]")
        .and_then(|s| s.value().parse::<u32>().ok())
        .unwrap_or(10);
    let word = |root: &Element, key: &str| root.get_attribute(&["data-", key].concat()).unwrap_or_default();
    let Some(out) = find::<Element>(&root, "[data-profile-out]") else { return };
    let _ = root.set_attribute("data-busy", "");
    for button in all::<Element>(&root, "[data-profile]") {
        set_attr(&button, "disabled", Some(""));
    }
    out.set_text_content(Some(&word(&root, "running").replace("{{count}}", &seconds.to_string())));
    spawn_local(async move {
        let path = if summary { "/api/admin/perf/profile?summary=1" } else { "/api/admin/perf/profile" };
        let body = JsValue::from_str(&json!({ "seconds": seconds }).to_string());
        let headers = [("content-type", "application/json")];
        let answer = api::raw("POST", path, Some(body), &headers, Some(seconds * 1000 + 30_000)).await;
        let _ = root.remove_attribute("data-busy");
        for button in all::<Element>(&root, "[data-profile]") {
            set_attr(&button, "disabled", None);
        }
        out.set_text_content(None);
        match answer {
            Ok(answer) if answer.ok() && summary => out.set_inner_html(&table(&root, &answer.body)),
            Ok(answer) if answer.ok() => {
                let name = format!("web-{}.cpuprofile", js_sys::Date::now() as u64);
                if save(&name, &answer.body.to_string()).is_some() {
                    toast::success(word(&root, "saved").replace("{{name}}", &name));
                } else {
                    toast::error(word(&root, "failed"));
                }
            }
            Ok(answer) if answer.status == 409 => {
                toast::error(word(&root, "busy-said"));
            }
            _ => {
                toast::error(word(&root, "failed"));
            }
        }
    });
}

fn save(name: &str, text: &str) -> Option<()> {
    let blob = web_sys::Blob::new_with_str_sequence(&js_sys::Array::of1(&text.into())).ok()?;
    let url = web_sys::Url::create_object_url_with_blob(&blob).ok()?;
    let link: HtmlAnchorElement = document().create_element("a").ok()?.unchecked_into();
    link.set_href(&url);
    link.set_download(name);
    link.click();
    web_sys::Url::revoke_object_url(&url).ok()
}

fn two(n: &Value) -> String {
    number((n.as_f64().unwrap_or(0.0) * 100.0).round() / 100.0)
}

fn table(root: &Element, result: &Value) -> String {
    let word = |key: &str| root.get_attribute(&["data-", key].concat()).unwrap_or_default();
    let title = word("result").replace("{{pid}}", &two(&result["pid"])).replace("{{count}}", &two(&result["seconds"]));
    let meta = word("meta")
        .replace("{{samples}}", &two(&result["sampleCount"]))
        .replace("{{idle}}", &two(&result["idlePercent"]));
    let rows: String = result["top"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| {
            let url = r["url"].as_str().unwrap_or_default();
            let place = if url.is_empty() {
                "—".to_owned()
            } else {
                let clean = url.strip_prefix("file://").unwrap_or(url);
                let skip = clean.chars().count().saturating_sub(69);
                let tail: String = clean.chars().skip(skip).collect();
                format!("{}{tail}:{}:{}", if skip > 0 { "…" } else { "" }, two(&r["line"]), two(&r["column"]))
            };
            [
                "<tr><td><code>",
                &esc(r["functionName"].as_str().unwrap_or_default()),
                "</code></td><td><code>",
                &esc(&place),
                "</code></td><td data-num>",
                &two(&r["selfMs"]),
                " ms</td><td data-num>",
                &two(&r["selfPercent"]),
                "%</td><td data-num>",
                &two(&r["samples"]),
                "</td></tr>",
            ]
            .concat()
        })
        .collect();
    let head = [("function", false), ("location", false), ("self-time", true), ("self-pct", true), ("samples", true)]
        .map(|(key, n)| {
            let (num, kind) = if n { (" data-num", "n") } else { ("", "s") };
            format!(r#"<th{num}><button type="button" data-sort="{kind}">{}</button></th>"#, esc(&word(key)))
        })
        .concat();
    let body = if rows.is_empty() {
        format!(r#"<p class="dk-empty">{}</p>"#, esc(&word("empty")))
    } else {
        format!(
            r#"<div class="dk-scroll" tabindex="0"><table class="dk-table"><thead><tr>{head}</tr></thead><tbody>{rows}</tbody></table></div>"#
        )
    };
    format!(r#"<h2>{}</h2><p class="dk-note">{}</p>{body}"#, esc(&title), esc(&meta))
}
