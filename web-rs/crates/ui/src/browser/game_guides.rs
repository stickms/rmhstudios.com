//! A player guide's editor and its history (`pages/game_guides.rs`): what `GuideView.tsx` and `GuideHistory.tsx` do.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;
use web_sys::{Element, Event, HtmlInputElement, HtmlSelectElement, HtmlTextAreaElement};

use super::dom::{all, find, focus, served, set_attr};
use super::lazy::{self, PostAsk};
use super::{api, listen, page_locale, stay};
use crate::calc::html::esc;
use crate::calc::readability;
use crate::calc::toolbox::words::{Line, Op, diff_lines, split_lines, summarise};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::islands::dialogs::{self, Confirm};
use crate::islands::toast;
use crate::ui::markdown;

/// How long the meter waits for more typing.
const PAUSE: Duration = Duration::from_millis(450);

pub fn attach() {
    if let Ok(Some(root)) = document().query_selector("[data-guide]") {
        guide(root);
    }
    if let Ok(Some(root)) = document().query_selector("[data-guide-history]") {
        history(root);
    }
}

fn attr(element: &Element, name: &str) -> String {
    element.get_attribute(name).unwrap_or_default()
}

fn target(event: &Event, selector: &str) -> Option<Element> {
    event.target()?.dyn_into::<Element>().ok()?.closest(selector).ok()?
}

fn went_wrong() {
    toast::error(use_t("games-hub").s("error", "Something went wrong"));
}

/* ── The guide ───────────────────────────────────────────────────────────── */

fn guide(root: Element) {
    let at = root.clone();
    listen(&root, "click", false, move |event| pressed(&at, &event));
    let at = root.clone();
    let typed = Rc::new(Cell::new(0_u32));
    listen(&root, "input", false, move |event| {
        check(&at);
        if target(&event, "textarea").is_none() {
            return;
        }
        let mine = typed.get() + 1;
        typed.set(mine);
        let (typed, at) = (typed.clone(), at.clone());
        set_timeout(
            move || {
                if typed.get() == mine {
                    meter(&at);
                }
            },
            PAUSE,
        );
    });
    let at = root.clone();
    listen(&root, "change", false, move |event| {
        if target(&event, "select").is_some() {
            meter(&at);
        }
    });
    meter(&root);
}

fn input(root: &Element, name: &str) -> Option<HtmlInputElement> {
    find(root, &["input[name=", name, "]"].concat())
}

fn area(root: &Element) -> Option<HtmlTextAreaElement> {
    find(root, "textarea[name=body]")
}

/// The title, body and note as they stand in the fields.
fn written(root: &Element) -> (String, String, String) {
    let title = input(root, "title").map(|i| i.value().trim().to_owned()).unwrap_or_default();
    let body = area(root).map(|a| a.value()).unwrap_or_default();
    let note = input(root, "summary").map(|i| i.value().trim().to_owned()).unwrap_or_default();
    (title, body, note)
}

fn check(root: &Element) {
    let (title, body, _) = written(root);
    let good = title.chars().count() >= 3 && !body.trim().is_empty();
    if let Some(save) = find::<Element>(root, "[data-g=save]") {
        set_attr(&save, "disabled", (!good || save.has_attribute("aria-busy")).then_some(""));
    }
}

fn editing(root: &Element, on: bool) {
    for (selector, shown) in [("[data-guide-read]", !on), ("[data-guide-editor]", on)] {
        if let Some(element) = find::<Element>(root, selector) {
            set_attr(&element, "hidden", (!shown).then_some(""));
        }
    }
}

fn preview(root: &Element, on: bool) {
    let Some(button) = find::<Element>(root, "[data-g=preview]") else { return };
    set_attr(&button, "aria-pressed", Some(if on { "true" } else { "false" }));
    for mode in all::<Element>(&button, "[data-mode]") {
        set_attr(&mode, "hidden", ((attr(&mode, "data-mode") == "preview") != on).then_some(""));
    }
    if let Some(label) = find::<Element>(&button, "[data-label]") {
        label.set_text_content(Some(&attr(&label, if on { "data-write" } else { "data-preview" })));
    }
    if let Some(shown) = find::<Element>(root, "[data-guide-preview]") {
        if let Some(prose) = shown.first_element_child() {
            let body = area(root).map(|a| a.value()).unwrap_or_default();
            prose.set_inner_html(&if on { markdown::render(&body) } else { String::new() });
        }
        set_attr(&shown, "hidden", (!on).then_some(""));
    }
    if let Some(area) = area(root) {
        set_attr(&area, "hidden", on.then_some(""));
    }
    meter(root);
}

/// Reading time, grade and the sentences worth splitting (`ReadabilityPanel.tsx`).
fn meter(root: &Element) {
    let Some(host) = find::<Element>(root, "[data-guide-meter]") else { return };
    let text = area(root).map(|a| a.value()).unwrap_or_default();
    let previewing = find::<Element>(root, "[data-g=preview][aria-pressed=true]").is_some();
    let shown = !previewing && !text.trim().is_empty();
    set_attr(&host, "hidden", (!shown).then_some(""));
    if !shown {
        return;
    }
    let english = find::<HtmlSelectElement>(&host, "select").is_none_or(|s| s.value() != "other");
    let t = use_t("f-reading");
    let read = readability::measure(&text, english);
    let muted = |inner: String| {
        [r#"<span class="inline-flex items-center gap-1.5 text-site-text-muted">"#, &inner, "</span>"].concat()
    };
    let option = |value: &str, label: &str, on: bool| {
        ["<option value=\"", value, if on { "\" selected>" } else { "\">" }, &esc(label), "</option>"].concat()
    };
    let language = t.s("draft-language", "Draft language");
    let grade = read.grade.map(|grade| {
        let said = t.with("grade-level", "Grade {{grade}}", &[("grade", &grade)]);
        muted([markup(Icon::Gauge, "size-4"), esc(&said)].concat())
    });
    let mut html = [
        r#"<div class="flex flex-wrap items-center gap-x-4 gap-y-2"><h3 class="font-semibold text-site-text">"#,
        &esc(t.s("readability-heading", "Readability")),
        "</h3>",
        &muted([markup(Icon::Clock, "size-4"), esc(&t.count("reading-time", "{{count}} min read", "{{count}} min read", read.minutes))].concat()),
        &muted(esc(&t.count("word-count", "{{count}} word", "{{count}} words", read.words))),
        grade.as_deref().unwrap_or_default(),
        r#"<label class="ms-auto flex items-center gap-2 text-site-text-muted"><span>"#,
        &esc(language),
        r#"</span><select class="h-9 w-32 rounded-site border border-site-border bg-site-surface px-3 text-site-text">"#,
        &option("en", t.s("lang-english", "English"), english),
        &option("other", t.s("lang-other", "Other"), !english),
        "</select></label></div>",
    ]
    .concat();
    let line = |text: &str| [r#"<p class="text-site-text-muted">"#, &esc(text), "</p>"].concat();
    if !english {
        html += &line(t.s(
            "grade-hidden",
            "The grade level is only calculated for English, so it is hidden rather than shown wrong.",
        ));
    }
    let at = readability::LONG_SENTENCE;
    if read.long.is_empty() {
        html += &line(&t.with("no-long-sentences", "No sentences of {{n}} or more words.", &[("n", &at)]));
    } else {
        let head = t
            .count(
                "long-sentences",
                "{{count}} sentence has {{n}} or more words",
                "{{count}} sentences have {{n}} or more words",
                read.long.len(),
            )
            .replace("{{n}}", &at.to_string());
        html +=
            &[r#"<div><p class="font-medium text-site-text">"#, &esc(&head), r#"</p><ul class="mt-1.5 space-y-1.5">"#]
                .concat();
        for (words, sentence) in read.long.iter().take(6) {
            let count = t.count("n-words", "{{n}} word", "{{n}} words", *words).replace("{{n}}", &words.to_string());
            html += &[
                r#"<li class="rounded-site-sm px-2.5 py-1.5 text-site-text-muted"><span class="me-2 font-mono text-xs font-semibold text-site-warning">"#,
                &esc(&count),
                "</span>",
                &esc(sentence),
                "</li>",
            ]
            .concat();
        }
        html += "</ul>";
        if read.long.len() > 6 {
            html += &line(&t.with("more-long-sentences", "…and {{count}} more", &[("count", &(read.long.len() - 6))]));
        }
        html += "</div>";
    }
    host.set_inner_html(&html);
}

fn busy(button: &Element, on: bool) {
    set_attr(button, "disabled", on.then_some(""));
    set_attr(button, "aria-busy", on.then_some("true"));
}

fn pressed(root: &Element, event: &Event) {
    let Some(button) = target(event, "button[data-g]") else { return };
    if button.has_attribute("disabled") {
        return;
    }
    match attr(&button, "data-g").as_str() {
        "edit" => {
            editing(root, true);
            meter(root);
            if let Some(title) = input(root, "title") {
                focus(&title);
            }
        }
        "cancel" => {
            // What was not saved is dropped.
            for name in ["title", "summary"] {
                if let Some(field) = input(root, name) {
                    field.set_value(&field.default_value());
                }
            }
            if let Some(field) = area(root) {
                field.set_value(&field.default_value().unwrap_or_default());
            }
            preview(root, false);
            check(root);
            editing(root, false);
        }
        "preview" => preview(root, button.get_attribute("aria-pressed").as_deref() != Some("true")),
        "save" => save(root, button),
        "publish" => publish(root, button),
        "delete" => delete(root),
        "report" => {
            let id = attr(&button, "data-id");
            spawn_local(async move {
                let _ = lazy::post_ask(PostAsk::Report("game-guide", id)).await;
            });
        }
        _ => {}
    }
}

fn save(root: &Element, button: Element) {
    let t = use_t("games-hub");
    let (title, body, note) = written(root);
    if title.chars().count() < 3 || body.trim().is_empty() {
        toast::error(t.s("guide-incomplete", "Add a title and some content"));
        return;
    }
    let (root, id, game) = (root.clone(), attr(root, "data-id"), attr(root, "data-game"));
    busy(&button, true);
    spawn_local(async move {
        if id.is_empty() {
            let sent = json!({ "gameId": game, "title": title, "body": body });
            match api::send::<Value>("POST", "/api/guides", &sent).await {
                Ok(made) => {
                    toast::success(t.s("guide-created", "Draft saved"));
                    let id = made["id"].as_str().unwrap_or_default();
                    stay::go(&["/games/", &game, "/guides/", id].concat());
                }
                Err(_) => went_wrong(),
            }
        } else {
            let mut sent = json!({ "title": title, "body": body });
            if !note.is_empty() {
                sent["note"] = note.into();
            }
            match api::send::<Value>("PUT", &["/api/guides/", &id].concat(), &sent).await {
                Ok(_) => {
                    if let Some(field) = input(&root, "title") {
                        field.set_default_value(&title);
                        field.set_value(&title);
                    }
                    if let Some(field) = area(&root) {
                        let _ = field.set_default_value(&body);
                    }
                    if let Some(field) = input(&root, "summary") {
                        field.set_value("");
                    }
                    if let Some(shown) = find::<Element>(&root, "[data-guide-shown]") {
                        shown.set_inner_html(&markdown::render(&body));
                    }
                    preview(&root, false);
                    editing(&root, false);
                    toast::success(t.s("guide-saved", "Guide saved"));
                }
                Err(_) => went_wrong(),
            }
        }
        busy(&button, false);
        check(&root);
    });
}

/// The button says what it will do next, at once; a refusal turns it back.
fn publish(root: &Element, button: Element) {
    let next = attr(&button, "data-published") != "true";
    let show = move |button: &Element, published: bool| {
        set_attr(button, "data-published", Some(if published { "true" } else { "false" }));
        if let Some(label) = find::<Element>(button, "[data-slot=button-label]") {
            label.set_text_content(Some(&attr(button, if published { "data-unpublish" } else { "data-publish" })));
        }
    };
    show(&button, next);
    let path = ["/api/guides/", &attr(root, "data-id"), "/publish"].concat();
    spawn_local(async move {
        let t = use_t("games-hub");
        match api::send::<Value>("POST", &path, &json!({ "published": next })).await {
            Ok(_) => {
                toast::success(if next { t.s("published", "Published") } else { t.s("unpublished", "Unpublished") });
            }
            Err(_) => show(&button, !next),
        }
    });
}

fn delete(root: &Element) {
    let (id, game) = (attr(root, "data-id"), attr(root, "data-game"));
    spawn_local(async move {
        let title = use_t("games-hub").s("delete-guide", "Delete this guide?").to_owned();
        if !dialogs::confirm(Confirm { title, danger: true, ..Default::default() }).await {
            return;
        }
        if api::act::<Value>("DELETE", &["/api/guides/", &id].concat()).await.is_ok() {
            stay::go(&["/games/", &game].concat());
        }
    });
}

/* ── The history ─────────────────────────────────────────────────────────── */

/// `GUIDE_DIFF_MAX_CHARS` and `GUIDE_DIFF_MAX_MIDDLE_LINES` (`components/games/guide-diff.ts`).
const MAX_CHARS: usize = 200_000;
const MAX_MIDDLE: usize = 2_500;
const CONTEXT: usize = 2;

#[derive(Default)]
struct History {
    /// Compared with the next version, not the current text.
    next: Cell<bool>,
    /// The versions asked for, by id.
    bodies: RefCell<HashMap<String, String>>,
}

fn history(root: Element) {
    dates(&root);
    let held = Rc::new(History::default());
    let at = root.clone();
    listen(&root, "click", false, move |event| {
        let Some(button) = target(&event, "button[data-g]") else { return };
        let Some(row) = button.closest("[data-rev]").ok().flatten() else { return };
        match attr(&button, "data-g").as_str() {
            "open" => {
                let on = attr(&button, "aria-pressed") != "true";
                open(&at, on.then_some(&row));
                if on {
                    compare(&at, &held, row);
                }
            }
            "mode" => {
                held.next.set(attr(&button, "data-mode") == "next");
                tabs(&at, held.next.get());
                compare(&at, &held, row);
            }
            "restore" => restore(&at, &held, &row, button),
            _ => {}
        }
    });
}

/// Each edit's moment in the reader's words and zone.
fn dates(root: &Element) {
    let lang = page_locale().code;
    for time in all::<Element>(root, "time[data-when]") {
        let at = js_sys::Date::new(&attr(&time, "datetime").into()).get_time();
        if !at.is_nan() {
            let options = [("dateStyle", "medium"), ("timeStyle", "short")];
            time.set_text_content(Some(&super::time::written(at, lang, &options)));
        }
    }
}

fn open(root: &Element, chosen: Option<&Element>) {
    for row in all::<Element>(root, "[data-rev]") {
        let on = chosen == Some(&row);
        if let Some(button) = find::<Element>(&row, "[data-g=open]") {
            set_attr(&button, "aria-pressed", Some(if on { "true" } else { "false" }));
        }
        if let Some(note) = find::<Element>(&row, "[data-note]") {
            note.set_class_name(if on { "t-heading block" } else { "t-body block font-medium" });
        }
        if let Some(panel) = find::<Element>(&row, "[data-panel]") {
            set_attr(&panel, "hidden", (!on).then_some(""));
        }
    }
}

fn tabs(root: &Element, next: bool) {
    for button in all::<Element>(root, "[data-g=mode]") {
        let on = (attr(&button, "data-mode") == "next") == next;
        set_attr(&button, "aria-selected", Some(if on { "true" } else { "false" }));
        if let Some(tab) = button.parent_element() {
            set_attr(&tab, "data-tab-active", Some(if on { "true" } else { "false" }));
            let list = tab.class_list();
            let _ = list.toggle_with_force("after:opacity-100", on);
            let _ = list.toggle_with_force("after:opacity-0", !on);
        }
    }
}

async fn version(held: &History, guide: &str, id: &str) -> Option<String> {
    if let Some(body) = held.bodies.borrow().get(id) {
        return Some(body.clone());
    }
    let path = ["/api/guides/", guide, "/revisions/", id].concat();
    let body = api::get::<Value>(&path).await.ok()?["body"].as_str()?.to_owned();
    held.bodies.borrow_mut().insert(id.to_owned(), body.clone());
    Some(body)
}

fn compare(root: &Element, held: &Rc<History>, row: Element) {
    let Some(panel) = find::<Element>(&row, "[data-diff]") else { return };
    panel.set_inner_html(r#"<div data-slot="skeleton" class="h-24 w-full"></div>"#);
    let next = held.next.get();
    let guide = attr(root, "data-id");
    let id = attr(&row, "data-rev");
    // The row above is the next-newer edit; above the newest there is only the current text.
    let newer = row.previous_element_sibling().filter(|_| next).map(|r| attr(&r, "data-rev"));
    let current = find::<HtmlTextAreaElement>(root, "[data-current]").map(|a| a.value()).unwrap_or_default();
    let held = held.clone();
    spawn_local(async move {
        let before = version(&held, &guide, &id).await;
        let after = match &newer {
            Some(newer) => version(&held, &guide, newer).await,
            None => Some(current),
        };
        // Another choice was made while this one was on its way.
        if held.next.get() != next {
            return;
        }
        let html = match (before, after) {
            (Some(before), Some(after)) => difference(&before, &after),
            _ => {
                let said = use_t("guide-history").s("version-failed", "Could not load that version");
                [r#"<p class="t-body text-site-danger">"#, &esc(said), "</p>"].concat()
            }
        };
        panel.set_inner_html(&html);
    });
}

/// `diffGuideBodies`: what the two texts share at both ends is set aside first. None over the limit.
fn lines(before: &str, after: &str) -> Option<Vec<Line>> {
    if before.chars().count() > MAX_CHARS || after.chars().count() > MAX_CHARS {
        return None;
    }
    let (a, b) = (split_lines(before), split_lines(after));
    let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let tail = a[head..].iter().rev().zip(b[head..].iter().rev()).take_while(|(x, y)| x == y).count();
    let (mid_a, mid_b) = (&a[head..a.len() - tail], &b[head..b.len() - tail]);
    if mid_a.len() + mid_b.len() > MAX_MIDDLE {
        return None;
    }
    let same = |text: &String| Line { op: Op::Equal, text: text.clone(), old: None, new: None };
    let mut out: Vec<Line> = a[..head].iter().map(same).collect();
    out.extend(diff_lines(mid_a, mid_b, false, false));
    out.extend(a[a.len() - tail..].iter().map(same));
    Some(out)
}

fn difference(before: &str, after: &str) -> String {
    let t = use_t("guide-history");
    let quiet = |said: &str| [r#"<p class="t-body text-site-text-muted">"#, &esc(said), "</p>"].concat();
    let Some(lines) = lines(before, after) else { return quiet(t.s("too-long", "Too long to compare")) };
    let (added, removed, _) = summarise(&lines);
    if added == 0 && removed == 0 {
        return quiet(t.s("identical", "No differences"));
    }
    let mut keep = vec![false; lines.len()];
    for (i, _) in lines.iter().enumerate().filter(|(_, line)| line.op != Op::Equal) {
        let hi = (lines.len() - 1).min(i + CONTEXT);
        keep[i.saturating_sub(CONTEXT)..=hi].fill(true);
    }
    let summary =
        t.with("diff-summary", "{{added}} added, {{removed}} removed", &[("added", &added), ("removed", &removed)]);
    let mut html = [
        r#"<div><p class="t-meta pb-2">"#,
        &esc(&summary),
        r#"</p><ol class="border-t border-b border-site-border py-2">"#,
    ]
    .concat();
    let gap = |html: &mut String, hidden: usize| {
        if hidden > 0 {
            let said = t.with("unchanged-lines", "{{lines}} unchanged lines", &[("lines", &hidden)]);
            *html += &[r#"<li class="t-meta py-1 ps-6">"#, &esc(&said), "</li>"].concat();
        }
    };
    let mut hidden = 0;
    for (line, kept) in lines.iter().zip(keep) {
        if !kept {
            hidden += 1;
            continue;
        }
        gap(&mut html, hidden);
        hidden = 0;
        let (tone, mark, said) = match line.op {
            Op::Insert => ("text-site-success", "+", t.s("line-added", "Added line")),
            Op::Delete => ("text-site-danger", "−", t.s("line-removed", "Removed line")),
            Op::Equal => ("text-site-text", " ", t.s("line-unchanged", "Unchanged line")),
        };
        html += &[
            r#"<li class="flex gap-2 font-mono t-body break-words whitespace-pre-wrap "#,
            tone,
            r#""><span class="w-4 shrink-0 text-center" aria-hidden="true">"#,
            mark,
            r#"</span><span class="sr-only">"#,
            &esc(said),
            r#"</span><span class="min-w-0 flex-1">"#,
            &if line.text.is_empty() { " ".to_owned() } else { esc(&line.text) },
            "</span></li>",
        ]
        .concat();
    }
    gap(&mut html, hidden);
    html + "</ol></div>"
}

fn restore(root: &Element, held: &Rc<History>, row: &Element, button: Element) {
    let (root, held) = (root.clone(), held.clone());
    let (guide, id) = (attr(&root, "data-id"), attr(row, "data-rev"));
    spawn_local(async move {
        let t = use_t("guide-history");
        let ask = Confirm {
            title: t.s("restore-confirm-title", "Restore this version?").to_owned(),
            description: Some(
                t.s("restore-confirm-body", "It becomes the current text. The text it replaces stays in the history.")
                    .to_owned(),
            ),
            confirm_label: Some(t.s("restore", "Restore this version").to_owned()),
            ..Default::default()
        };
        if !dialogs::confirm(ask).await {
            return;
        }
        busy(&button, true);
        let path = ["/api/guides/", &guide, "/revisions/", &id, "/restore"].concat();
        if api::act::<Value>("POST", &path).await.is_err() {
            toast::error(t.s("restore-failed", "Could not restore that version"));
            busy(&button, false);
            return;
        }
        held.next.set(false);
        // The list and the current text, as the server has them now.
        let location = window().location();
        let fresh = served(&location.pathname().unwrap_or_default())
            .await
            .and_then(|page| page.query_selector("[data-guide-history]").ok().flatten());
        match fresh {
            Some(fresh) => {
                root.set_inner_html(&fresh.inner_html());
                dates(&root);
                toast::success(t.s("restored", "Version restored"));
            }
            None => {
                let _ = location.reload();
            }
        }
    });
}
