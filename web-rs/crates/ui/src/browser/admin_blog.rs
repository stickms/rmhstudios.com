//! The Log's desk in the browser (`MDXEditor.tsx`): saving, scheduling, the proof, uploads, a count of the words and
//! the older versions against the text in hand. The words are on the page (`[data-log-words]`).

use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Value, json};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{Element, Event, FormData, HtmlFormElement, HtmlInputElement, HtmlSelectElement, HtmlTextAreaElement};

use super::dom::{all, build, esc, find, set_attr};
use super::{api, listen, stay};
use crate::address::segment;
use crate::calc::compose::trim;
use crate::calc::toolbox::words::{Op, diff_lines};
use crate::islands::toast;
use crate::ui::markdown;

pub fn attach() {
    let Ok(Some(editor)) = document().query_selector("[data-blog-editor]") else { return };
    let Ok(Some(desk)) = document().query_selector("[data-desk]") else { return };
    local_fields(&editor);
    watch(&editor);
    meter(&editor);
    let at = editor.clone();
    listen(&desk, "click", false, move |event| click(&at, &event));
    let at = editor.clone();
    listen(&desk, "submit", false, move |event| submit(&at, &event));
    let at = editor.clone();
    listen(&desk, "change", false, move |event| change(&at, &event));
    let at = editor.clone();
    let turn = StoredValue::new_local(0u32);
    listen(&desk, "input", false, move |_| {
        watch(&at);
        let mine = turn.get_value() + 1;
        turn.set_value(mine);
        let at = at.clone();
        set_timeout(
            move || {
                if turn.try_get_value() == Some(mine) {
                    meter(&at);
                }
            },
            Duration::from_millis(400),
        );
    });
}

fn target(event: &Event) -> Option<Element> {
    event.target()?.dyn_into::<Element>().ok()
}

fn near(of: &Element, selector: &str) -> Option<Element> {
    of.closest(selector).ok().flatten()
}

fn word(editor: &Element, name: &str) -> String {
    find::<Element>(editor, "[data-log-words]")
        .and_then(|w| w.get_attribute(&["data-", name].concat()))
        .unwrap_or_default()
}

fn held(editor: &Element, selector: &str) -> String {
    let Some(field) = find::<Element>(editor, selector) else { return String::new() };
    if let Some(input) = field.dyn_ref::<HtmlInputElement>() {
        input.value()
    } else if let Some(area) = field.dyn_ref::<HtmlTextAreaElement>() {
        area.value()
    } else {
        field.dyn_ref::<HtmlSelectElement>().map(HtmlSelectElement::value).unwrap_or_default()
    }
}

fn field(editor: &Element, name: &str) -> String {
    held(editor, &["[data-log] [name=", name, "]"].concat())
}

fn ticked(editor: &Element, name: &str) -> bool {
    find::<HtmlInputElement>(editor, &["[data-log] [name=", name, "]"].concat()).is_some_and(|b| b.checked())
}

fn put(editor: &Element, selector: &str, value: &str) {
    let Some(field) = find::<Element>(editor, selector) else { return };
    if let Some(input) = field.dyn_ref::<HtmlInputElement>() {
        input.set_value(value);
    } else if let Some(area) = field.dyn_ref::<HtmlTextAreaElement>() {
        area.set_value(value);
    }
}

fn content(editor: &Element) -> String {
    held(editor, "[data-content]")
}

/// An ISO instant as the reader's own `datetime-local` value, and back.
fn local_fields(editor: &Element) {
    for input in all::<HtmlInputElement>(editor, "input[data-at]") {
        let at = input.get_attribute("data-at").unwrap_or_default();
        let date = js_sys::Date::new(&JsValue::from_str(&at));
        if at.is_empty() || date.get_time().is_nan() {
            continue;
        }
        let two = |n: u32| if n < 10 { format!("0{n}") } else { n.to_string() };
        let value = format!(
            "{}-{}-{}T{}:{}",
            date.get_full_year(),
            two(date.get_month() + 1),
            two(date.get_date()),
            two(date.get_hours()),
            two(date.get_minutes())
        );
        input.set_value(&value);
    }
}

fn iso(local: &str) -> Option<String> {
    let date = js_sys::Date::new(&JsValue::from_str(local));
    (!local.is_empty() && !date.get_time().is_nan()).then(|| date.to_iso_string().into())
}

/// Nothing is saved while there is no text.
fn watch(editor: &Element) {
    let empty = trim(&content(editor)).is_empty();
    let Ok(Some(page)) = document().query_selector(".dk-main") else { return };
    for button in all::<Element>(&page, "[data-blog=draft],[data-blog=published],[data-blog=schedule-open]") {
        if !editor.has_attribute("data-busy") {
            set_attr(&button, "disabled", empty.then_some(""));
        }
    }
}

/// Words, reading time, grade and the long sentences (`ReadabilityPanel.tsx`, `lib/creator/readability.ts`).
fn meter(editor: &Element) {
    const WPM: usize = 238;
    const LONG: usize = 30;
    const SHOWN: usize = 6;
    let Some(at) = find::<Element>(editor, "[data-meter]") else { return };
    let Some(out) = find::<Element>(&at, "[data-meter-said]") else { return };
    let text = content(editor);
    // Code is not read as prose.
    let prose: String = text.split("```").step_by(2).collect();
    let counts = crate::calc::toolbox::text::count(&prose);
    set_attr(&at, "hidden", (counts.words == 0).then_some(""));
    let english = find::<HtmlSelectElement>(&at, "select").is_none_or(|s| s.value() == "en");
    let mut said = vec![
        word(editor, "words").replace("{{count}}", &counts.words.to_string()),
        word(editor, "minutes").replace("{{count}}", &counts.words.div_ceil(WPM).max(1).to_string()),
    ];
    let grade = crate::calc::toolbox::text::readability(&counts).filter(|_| english);
    if let Some([_, grade, ..]) = grade {
        said.push(word(editor, "grade").replace("{{grade}}", &format!("{:.0}", grade.max(0.0))));
    }
    let mut html = ["<p>", &esc(&said.join(" · ")), "</p>"].concat();
    if !english {
        html.extend(["<p>", &esc(&word(editor, "grade-hidden")), "</p>"]);
    }
    let long: Vec<(usize, String)> = prose
        .split_inclusive(['.', '!', '?', '\n'])
        .map(str::trim)
        .filter_map(|sentence| {
            let n = sentence.split_whitespace().count();
            (n >= LONG).then(|| (n, sentence.split_whitespace().collect::<Vec<_>>().join(" ")))
        })
        .collect();
    if !long.is_empty() {
        let title =
            word(editor, "long").replace("{{count}}", &long.len().to_string()).replace("{{n}}", &LONG.to_string());
        html.extend(["<p><b>", &esc(&title), "</b></p><ul>"]);
        for (n, sentence) in long.iter().take(SHOWN) {
            let excerpt: String = if sentence.chars().count() > 140 {
                sentence.chars().take(137).chain(['…']).collect()
            } else {
                sentence.clone()
            };
            let n = word(editor, "n-words").replace("{{n}}", &n.to_string());
            html.extend(["<li><b>", &esc(&n), "</b> ", &esc(&excerpt), "</li>"]);
        }
        html.push_str("</ul>");
    }
    out.set_inner_html(&html);
}

fn proof(editor: &Element) {
    let Some(body) = find::<Element>(editor, "[data-proof-body]") else { return };
    let title = field(editor, "title");
    let title = if title.is_empty() { body.get_attribute("data-untitled").unwrap_or_default() } else { title };
    let description = field(editor, "description");
    let mut html = ["<h1 dir=\"auto\">", &esc(&title), "</h1>"].concat();
    if !description.is_empty() {
        html.extend(["<p class=\"pb-lede\" dir=\"auto\">", &esc(&description), "</p>"]);
    }
    html.push_str("<div class=\"t-prose\" dir=\"auto\">");
    html.push_str(&markdown::render(&content(editor)));
    html.push_str("</div>");
    body.set_inner_html(&html);
}

fn open_schedule(editor: &Element, open: bool) {
    if let Some(form) = find::<Element>(editor, "[data-schedule]") {
        set_attr(&form, "hidden", (!open).then_some(""));
    }
    if let Ok(Some(button)) = document().query_selector("[data-blog=schedule-open]") {
        set_attr(&button, "aria-expanded", Some(if open { "true" } else { "false" }));
    }
}

fn click(editor: &Element, event: &Event) {
    let Some(at) = target(event) else { return };
    if let Some(button) = near(&at, "[data-revision]") {
        revision(editor, &button);
        return;
    }
    if let Some(button) = near(&at, "[data-restore]") {
        restore(editor, &button);
        return;
    }
    let Some(button) = near(&at, "[data-blog]") else { return };
    match button.get_attribute("data-blog").unwrap_or_default().as_str() {
        "draft" => save(editor, "draft", None, "draft"),
        "published" => save(editor, "published", None, "published"),
        "unpublish" => save(editor, "draft", None, "unpublish"),
        "schedule-open" => {
            let shut = find::<Element>(editor, "[data-schedule]").is_some_and(|f| f.has_attribute("hidden"));
            open_schedule(editor, shut);
        }
        "schedule-close" => open_schedule(editor, false),
        "refresh" => proof(editor),
        "preview-toggle" => {
            let showing = editor.has_attribute("data-proofing");
            if !showing {
                proof(editor);
            }
            set_attr(editor, "data-proofing", (!showing).then_some(""));
            let label = button.get_attribute(if showing { "data-show" } else { "data-hide" }).unwrap_or_default();
            button.set_text_content(Some(&label));
        }
        _ => {}
    }
}

fn schedule(editor: &Element, at: &str) {
    let ahead = js_sys::Date::new(&JsValue::from_str(at)).get_time() - js_sys::Date::now();
    if ahead.is_nan() || ahead > 366.0 * 86_400_000.0 {
        toast::error(word(editor, "invalid"));
    } else if ahead < 5.0 * 60_000.0 {
        toast::error(word(editor, "too-soon"));
    } else {
        save(editor, "scheduled", Some(at.to_owned()), "scheduled");
    }
}

fn submit(editor: &Element, event: &Event) {
    let Some(form) = target(event) else { return };
    if form.has_attribute("data-schedule") {
        event.prevent_default();
        match iso(&held(editor, "[data-schedule] [name=publishAt]")) {
            Some(at) => schedule(editor, &at),
            None => {
                toast::error(word(editor, "invalid"));
            }
        }
        return;
    }
    if !form.has_attribute("data-log") {
        return;
    }
    // Enter saves and never publishes by accident: a live Log is updated, a scheduled one stays scheduled.
    event.prevent_default();
    let status = word(editor, "status");
    let at = word(editor, "publish-at");
    if status == "scheduled" && !at.is_empty() {
        schedule(editor, &at);
    } else {
        let to = if status == "published" { "published" } else { "draft" };
        save(editor, to, None, to);
    }
}

fn save(editor: &Element, status: &'static str, publish_at: Option<String>, action: &'static str) {
    if editor.has_attribute("data-busy") {
        return;
    }
    let Some(form) = find::<HtmlFormElement>(editor, "[data-log]") else { return };
    if !form.report_validity() || trim(&content(editor)).is_empty() {
        return;
    }
    let newsroom = ticked(editor, "newsroomOnly");
    let announcement = ticked(editor, "announcement") && !newsroom;
    let expires = iso(&field(editor, "expires")).filter(|_| announcement);
    let tags: Vec<String> =
        field(editor, "tags").split(',').map(str::trim).filter(|t| !t.is_empty()).map(str::to_owned).collect();
    let body = json!({
        "title": field(editor, "title"),
        "slug": field(editor, "slug"),
        "date": field(editor, "date"),
        "description": field(editor, "description"),
        "image": field(editor, "image"),
        "tags": tags,
        "content": content(editor),
        "isEdit": find::<Element>(editor, "[data-log-words][data-edit]").is_some(),
        "status": status,
        "publishAt": publish_at,
        "announcement": announcement,
        "business": if newsroom { "rmh-pmc".to_owned() } else { field(editor, "business") },
        "newsroomOnly": newsroom,
        "announcementExpiresAt": expires,
    });
    let said = word(
        editor,
        match action {
            "unpublish" => "saved-unpublished",
            "scheduled" => "saved-scheduled",
            "draft" => "saved-draft",
            _ => "saved-published",
        },
    );
    set_attr(editor, "data-busy", Some(""));
    let failed = word(editor, "failed");
    let back = word(editor, "back");
    let editor = editor.clone();
    spawn_local(async move {
        match api::send::<Value>("POST", "/api/admin/blog", &body).await {
            Ok(_) => {
                toast::success(said);
                stay::go(&back);
            }
            Err(error) => {
                toast::error(error.message.filter(|m| !m.is_empty() && error.status != 0).unwrap_or(failed));
                set_attr(&editor, "data-busy", None);
            }
        }
    });
}

fn change(editor: &Element, event: &Event) {
    if target(event).is_some_and(|t| near(&t, "[data-meter]").is_some()) {
        meter(editor);
        return;
    }
    let Some(input) = target(event).and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else { return };
    if input.has_attribute("data-blog-file") {
        import(editor, &input);
    } else if input.has_attribute("data-blog-media") {
        media(editor, &input);
    } else if matches!(input.name().as_str(), "announcement" | "newsroomOnly") {
        let newsroom = ticked(editor, "newsroomOnly");
        if let Some(announce) = find::<HtmlInputElement>(editor, "[data-log] [name=announcement]") {
            announce.set_disabled(newsroom);
            if newsroom {
                announce.set_checked(false);
                if let Some(select) = find::<HtmlSelectElement>(editor, "[data-log] [name=business]") {
                    select.set_value("rmh-pmc");
                }
            }
        }
        for part in all::<Element>(editor, "[data-when=announcement]") {
            set_attr(&part, "hidden", (!ticked(editor, "announcement")).then_some(""));
        }
    }
}

fn import(editor: &Element, input: &HtmlInputElement) {
    let Some(file) = input.files().and_then(|f| f.get(0)) else { return };
    input.set_value("");
    let done = word(editor, "imported").replace("{{name}}", &file.name());
    let failed = word(editor, "import-failed");
    let editor = editor.clone();
    spawn_local(async move {
        match JsFuture::from(file.text()).await.ok().and_then(|t| t.as_string()) {
            Some(text) => {
                put(&editor, "[data-content]", &text);
                watch(&editor);
                meter(&editor);
                toast::success(done);
            }
            None => {
                toast::error(failed);
            }
        }
    });
}

fn media(editor: &Element, input: &HtmlInputElement) {
    let Some(file) = input.files().and_then(|f| f.get(0)) else { return };
    input.set_value("");
    let Ok(form) = FormData::new() else { return };
    if form.append_with_blob_and_filename("file", &file, &file.name()).is_err() {
        return;
    }
    let label = find::<Element>(editor, "[data-media-label]");
    let said = label.as_ref().and_then(|l| l.text_content()).unwrap_or_default();
    if let Some(label) = &label {
        label.set_text_content(Some(&word(editor, "uploading")));
    }
    set_attr(input, "disabled", Some(""));
    let failed = word(editor, "media-failed");
    let (editor, input) = (editor.clone(), input.clone());
    spawn_local(async move {
        let answer = api::raw("POST", "/api/admin/blog/media", Some(form.into()), &[], None).await;
        match answer {
            Ok(answer) if answer.ok() => {
                let name = file.name();
                let alt = name.rsplit_once('.').map_or(name.as_str(), |(a, _)| a).replace(['[', ']'], "");
                let url = answer.body["url"].as_str().unwrap_or_default();
                insert(&editor, &format!("![{alt}]({url})"));
            }
            Ok(answer) => {
                toast::error(answer.body["error"].as_str().map_or(failed, str::to_owned));
            }
            Err(_) => {
                toast::error(failed);
            }
        }
        if let Some(label) = label {
            label.set_text_content(Some(&said));
        }
        set_attr(&input, "disabled", None);
    });
}

/// On a line of its own at the cursor.
fn insert(editor: &Element, snippet: &str) {
    let Some(area) = find::<HtmlTextAreaElement>(editor, "[data-content]") else { return };
    // The browser counts in UTF-16.
    let text: Vec<u16> = area.value().encode_utf16().collect();
    let at = area.selection_start().ok().flatten().map_or(text.len(), |n| n as usize).min(text.len());
    let before = String::from_utf16_lossy(&text[..at]);
    let after = String::from_utf16_lossy(&text[at..]);
    let lead = if before.is_empty() || before.ends_with('\n') { "" } else { "\n" };
    let tail = if after.starts_with('\n') { "" } else { "\n" };
    area.set_value(&[&before, lead, snippet, tail, &after].concat());
    let _ = area.focus();
    watch(editor);
    meter(editor);
}

fn revision(editor: &Element, button: &Element) {
    let Some(row) = button.parent_element() else { return };
    if let Some(open) = find::<Element>(&row, ".pb-diff") {
        open.remove();
        set_attr(button, "aria-expanded", Some("false"));
        return;
    }
    set_attr(button, "aria-expanded", Some("true"));
    let id = button.get_attribute("data-revision").unwrap_or_default();
    // The Log's saved address, whatever has been typed over it since.
    let slug =
        find::<HtmlInputElement>(editor, "[data-log] [name=slug]").map(|i| i.default_value()).unwrap_or_default();
    let path = ["/api/admin/blog/", &segment(&slug), "/revisions/", &segment(&id)].concat();
    let editor = editor.clone();
    spawn_local(async move {
        let html = match api::get::<Value>(&path).await {
            Ok(answer) => compared(&editor, &answer["revision"]),
            Err(_) => {
                ["<div class=\"pb-diff\"><p role=\"alert\">", &esc(&word(&editor, "rev-error")), "</p></div>"].concat()
            }
        };
        if find::<Element>(&row, ".pb-diff").is_none()
            && let Some(node) = build(&html)
        {
            let _ = row.append_child(&node);
        }
    });
}

fn lines(text: &str) -> Vec<String> {
    let text = text.replace("\r\n", "\n");
    text.strip_suffix('\n').unwrap_or(&text).split('\n').map(str::to_owned).collect()
}

fn compared(editor: &Element, revision: &Value) -> String {
    const MOST: usize = 200;
    let then = revision["content"].as_str().unwrap_or_default();
    let now = content(editor);
    let diff = diff_lines(&lines(then), &lines(&now), false, false);
    let changed: Vec<_> = diff.iter().filter(|l| l.op != Op::Equal).collect();
    let added = changed.iter().filter(|l| l.op == Op::Insert).count();
    let summary = word(editor, "summary")
        .replace("{{added}}", &added.to_string())
        .replace("{{removed}}", &(changed.len() - added).to_string());
    let mut html = ["<div class=\"pb-diff\"><p class=\"dk-note\">", &esc(&summary), "</p>"].concat();
    let tags: Vec<&str> =
        revision["tags"].as_array().map(|t| t.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    if revision["title"].as_str().unwrap_or_default() != field(editor, "title")
        || revision["description"].as_str().unwrap_or_default() != field(editor, "description")
        || tags.join(", ") != field(editor, "tags")
    {
        html.extend(["<p class=\"dk-note\">", &esc(&word(editor, "meta-differs")), "</p>"]);
    }
    if changed.is_empty() {
        html.extend(["<p>", &esc(&word(editor, "same")), "</p>"]);
    } else {
        html.extend(["<pre class=\"dk-pre\" tabindex=\"0\" aria-label=\"", &esc(&word(editor, "diff-label")), "\">"]);
        for line in changed.iter().take(MOST) {
            let (class, mark) = if line.op == Op::Insert { ("pb-added", "+ ") } else { ("pb-removed", "- ") };
            html.extend(["<span class=\"", class, "\">", mark, &esc(&line.text), "</span>\n"]);
        }
        if changed.len() > MOST {
            let more = word(editor, "diff-more").replace("{{more}}", &(changed.len() - MOST).to_string());
            html.extend(["<span>", &esc(&more), "</span>"]);
        }
        html.push_str("</pre>");
    }
    // The version rides on its own button, to be put back.
    html.extend([
        "<button type=\"button\" class=\"dk-btn\" data-restore=\"",
        &esc(&revision.to_string()),
        "\">",
        &esc(&word(editor, "restore")),
        "</button></div>",
    ]);
    html
}

fn restore(editor: &Element, button: &Element) {
    let Some(revision) = button.get_attribute("data-restore").and_then(|r| serde_json::from_str::<Value>(&r).ok())
    else {
        return;
    };
    let said = |key: &str| revision[key].as_str().unwrap_or_default().to_owned();
    put(editor, "[data-log] [name=title]", &said("title"));
    put(editor, "[data-log] [name=description]", &said("description"));
    let tags: Vec<&str> =
        revision["tags"].as_array().map(|t| t.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    put(editor, "[data-log] [name=tags]", &tags.join(", "));
    put(editor, "[data-content]", &said("content"));
    watch(editor);
    meter(editor);
    toast::success(word(editor, "restored"));
}
