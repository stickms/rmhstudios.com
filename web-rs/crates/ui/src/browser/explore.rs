//! Explore's results and a tag's page in the browser: searching as the reader types, the wider second pass, the AI
//! answer, saved searches and the next page of a tag. The server draws every list.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use serde::Deserialize;
use serde::de::IgnoredAny;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, HtmlElement, HtmlInputElement};

use super::dom::{build, find, set_attr};
use super::{api, listen};
use crate::i18n::use_t;
use crate::islands::toast;

/// How long a search waits for more typing.
const PAUSE: Duration = Duration::from_millis(250);

pub fn attach() {
    if let Ok(Some(tag)) = document().query_selector("[data-tag-page]") {
        let page = tag.clone();
        listen(&tag, "click", false, move |event| more(&page, &event));
    }
    let Ok(Some(root)) = document().query_selector("[data-explore]") else { return };
    let latest = Rc::new(Cell::new(0));
    widen(&root, &latest);
    stage(&root);
    let asked = root.clone();
    listen(&root, "submit", false, move |event| ask_feed(&asked, &event));
    let (page, mine) = (root.clone(), latest.clone());
    listen(&root, "input", false, move |event| {
        // The search field alone: "Ask the feed" has a field of its own.
        let on = event.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok());
        if on.is_some_and(|field| field.type_() == "search") {
            typed(&page, &mine);
        }
    });
    let page = root.clone();
    listen(&root, "click", false, move |event| click(&page, &event));
}

fn say(of: &Element, name: &str) -> String {
    of.get_attribute(name).unwrap_or_default()
}

fn target(event: &Event) -> Option<Element> {
    let found = "[data-act], [data-more], [data-follow], [data-why]";
    event.target()?.dyn_into::<Element>().ok()?.closest(found).ok()?
}

fn field(root: &Element) -> String {
    find::<HtmlInputElement>(root, "input[type=search]")
        .map(|input| input.value().trim().to_owned())
        .unwrap_or_default()
}

/// The page's address for what is typed, keeping the view.
fn address(root: &Element, query: &str) -> String {
    let path = window().location().pathname().unwrap_or_default();
    let view = say(root, "data-view");
    let query = String::from(js_sys::encode_uri_component(query));
    let tab = if view == "top" { String::new() } else { ["&tab=", &view].concat() };
    [&path, "?q=", &query, &tab].concat()
}

fn typed(root: &Element, latest: &Rc<Cell<u32>>) {
    let mine = latest.get() + 1;
    latest.set(mine);
    let (root, latest) = (root.clone(), latest.clone());
    set_timeout(
        move || {
            if latest.get() != mine {
                return;
            }
            let query = field(&root);
            // Cleared: the map of the site is the page without a query.
            if query.is_empty() {
                let view = say(&root, "data-view");
                let path = window().location().pathname().unwrap_or_default();
                let tab = if view == "top" { String::new() } else { ["?tab=", &view].concat() };
                super::go(&[path, tab].concat());
            } else if query.chars().count() >= 2 {
                search(root, latest, mine, query, false);
            }
        },
        PAUSE,
    );
}

fn search(root: Element, latest: Rc<Cell<u32>>, mine: u32, query: String, assist: bool) {
    leptos::task::spawn_local(async move {
        let encoded = String::from(js_sys::encode_uri_component(&query));
        let mut path = ["/api/rs/explore-results?q=", &encoded, "&tab=", &say(&root, "data-view")].concat();
        if assist {
            path.push_str("&assist=1");
        }
        // A failed search keeps what is shown.
        let Ok(html) = api::part(&path).await else { return };
        if latest.get() != mine {
            return;
        }
        // The stage is going: its painter is told by being taken out of the page (`host.ts` sees it leave the view).
        let Some(there) = find::<Element>(&root, "[data-results]") else { return };
        there.set_outer_html(&html);
        if assist {
            return;
        }
        let at = address(&root, &query);
        if let Ok(history) = window().history() {
            let _ = history.replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(&at));
        }
        for tab in super::dom::all::<Element>(&root, ".ex-tabs a") {
            retarget(&tab, &query);
        }
        if let Some(ask) = find::<Element>(&root, "[data-ask]") {
            fresh(&ask, &query);
        }
        if let Some(saved) = find::<Element>(&root, "[data-saved]") {
            set_attr(&saved, "data-saved", Some(&query));
            offer(&saved);
        }
        widen(&root, &latest);
    });
}

/// Thin results are asked for again with a model's help, once the reader has stopped.
fn widen(root: &Element, latest: &Rc<Cell<u32>>) {
    if find::<Element>(root, "[data-results][data-weak]").is_none() {
        return;
    }
    let (root, latest, mine) = (root.clone(), latest.clone(), latest.get());
    set_timeout(
        move || {
            if latest.get() == mine {
                let query = field(&root);
                search(root, latest, mine, query, true);
            }
        },
        PAUSE * 2,
    );
}

/// A tab that answers queries carries the new one.
fn retarget(tab: &Element, query: &str) {
    let Some(href) = tab.get_attribute("href") else { return };
    let Some((path, params)) = href.split_once('?') else { return };
    if !params.starts_with("q=") {
        return;
    }
    let rest = params.split_once('&').map(|(_, rest)| ["&", rest].concat()).unwrap_or_default();
    let query = String::from(js_sys::encode_uri_component(query));
    set_attr(tab, "href", Some(&[path, "?q=", &query, &rest].concat()));
}

/// The AI button for another query: its answer is gone and its words are the new ones.
fn fresh(ask: &Element, query: &str) {
    let was = say(ask, "data-ask");
    set_attr(ask, "data-ask", Some(query));
    if let Some(answer) = find::<Element>(ask, ".ex-answer") {
        answer.remove();
    }
    let Some(button) = find::<Element>(ask, "[data-act=ask]") else { return };
    set_attr(&button, "hidden", None);
    if let Some(words) = find::<Element>(&button, "span") {
        let text = words.text_content().unwrap_or_default().replace(&was, query);
        words.set_text_content(Some(&text));
    }
}

fn click(root: &Element, event: &Event) {
    let Some(button) = target(event) else { return };
    if let Some(id) = button.get_attribute("data-follow") {
        return follow(button, id);
    }
    if let Some(tag) = button.get_attribute("data-why") {
        return why(root.clone(), &button, tag);
    }
    match button.get_attribute("data-act").as_deref() {
        Some("surprise") => super::palette::surprise(),
        Some("ask" | "retry") => {
            if let Some(ask) = button.closest("[data-ask]").ok().flatten() {
                answer(ask);
            }
        }
        act => {
            let Some(saved) = find::<Element>(root, "[data-saved]") else { return };
            match act {
                Some("save") => save(saved, button),
                Some("alert") => alert(saved, button),
                Some("forget") => forget(button),
                Some("copy") => copy(&saved, &button.get_attribute("data-op").unwrap_or_default()),
                _ => {}
            }
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    #[serde(default)]
    answer: String,
    #[serde(default)]
    source_count: usize,
}

fn answer(ask: Element) {
    let query = say(&ask, "data-ask");
    if let Some(button) = find::<Element>(&ask, "[data-act=ask]") {
        set_attr(&button, "hidden", Some(""));
    }
    if let Some(old) = find::<Element>(&ask, ".ex-answer") {
        old.remove();
    }
    let Some(sheet) = build(r#"<div class="ex-answer" role="status"><strong class="t-label"></strong><p></p></div>"#)
    else {
        return;
    };
    let put = |selector: &str, text: &str| {
        if let Some(part) = find::<Element>(&sheet, selector) {
            part.set_text_content(Some(text));
        }
    };
    put("strong", &say(&ask, "data-say-label"));
    put("p", &say(&ask, "data-say-working"));
    let _ = ask.append_child(&sheet);
    leptos::task::spawn_local(async move {
        let found = api::send::<Answer>("POST", "/api/ai/search", &json!({ "q": query })).await;
        // Another query since: this answer is nobody's.
        if say(&ask, "data-ask") != query {
            return;
        }
        let Some(words) = find::<Element>(&sheet, "p") else { return };
        match found {
            Ok(found) => {
                let mut text = found.answer;
                if found.source_count > 0 {
                    let t = use_t("feed");
                    let (one, other) = ("Based on {{count}} result below", "Based on {{count}} results below");
                    let based = t.count("ai-based-on", one, other, found.source_count);
                    text = [&text, "\n\n", &based].concat();
                }
                words.set_text_content(Some(&text));
            }
            Err(_) => {
                words.set_text_content(Some(&say(&ask, "data-say-failed")));
                if let Some(again) = build(
                    r#"<button type="button" data-slot="button" data-variant="default" data-act="retry" class="min-h-11 px-4"></button>"#,
                ) {
                    again.set_text_content(Some(&say(&ask, "data-say-retry")));
                    let _ = sheet.append_child(&again);
                }
            }
        }
    });
}

/// Save is offered for a query that is not kept yet.
fn offer(saved: &Element) {
    let query = say(saved, "data-saved");
    let known = super::dom::all::<Element>(saved, "li a").iter().any(|a| a.text_content().as_deref() == Some(&query));
    if let Some(button) = find::<Element>(saved, "[data-act=save]") {
        set_attr(&button, "hidden", (known || query.is_empty()).then_some(""));
        set_attr(&button, "disabled", None);
    }
}

fn save(saved: Element, button: Element) {
    let query = say(&saved, "data-saved");
    set_attr(&button, "disabled", Some(""));
    leptos::task::spawn_local(async move {
        let sent = api::send::<Value>("POST", "/api/search/saved", &json!({ "query": query })).await;
        match sent {
            Ok(made) => {
                if let (Some(id), Some(list)) = (made["saved"]["id"].as_str(), find::<Element>(&saved, "ul"))
                    && let Some(row) = find::<web_sys::HtmlTemplateElement>(&saved, "template")
                        .and_then(|template| build(template.inner_html().trim()))
                {
                    set_attr(&row, "data-id", Some(id));
                    if let Some(link) = find::<Element>(&row, "a") {
                        link.set_text_content(Some(&query));
                        let q = String::from(js_sys::encode_uri_component(&query));
                        let path = link.get_attribute("href").unwrap_or_default();
                        let path = path.split('?').next().unwrap_or_default();
                        set_attr(&link, "href", Some(&[path, "?q=", &q].concat()));
                    }
                    let _ = list.prepend_with_node_1(&row);
                    toast::success(say(&saved, "data-say-saved"));
                }
            }
            Err(error) => {
                toast::error(error.message.unwrap_or_else(|| say(&saved, "data-say-failed")));
            }
        }
        offer(&saved);
    });
}

fn row_of(button: &Element) -> Option<(Element, String)> {
    let row = button.closest("li").ok()??;
    let path = ["/api/search/saved/", &row.get_attribute("data-id")?].concat();
    Some((row, path))
}

fn alert(saved: Element, button: Element) {
    let Some((_, path)) = row_of(&button) else { return };
    let on = button.get_attribute("aria-pressed").as_deref() != Some("true");
    set_attr(&button, "aria-pressed", Some(if on { "true" } else { "false" }));
    let label = say(&saved, if on { "data-say-on" } else { "data-say-off" });
    set_attr(&button, "aria-label", Some(&label));
    set_attr(&button, "title", Some(&label));
    leptos::task::spawn_local(async move {
        let _ = api::send::<IgnoredAny>("PATCH", &path, &json!({ "alerts": on })).await;
    });
}

fn forget(button: Element) {
    let Some((row, path)) = row_of(&button) else { return };
    let saved = row.closest("[data-saved]").ok().flatten();
    // The row that had the focus is going: its neighbour, else Save, takes it.
    let next = row
        .next_element_sibling()
        .or_else(|| row.previous_element_sibling())
        .and_then(|near| find::<HtmlElement>(&near, "a"));
    row.remove();
    if let Some(saved) = saved {
        offer(&saved);
        if let Some(next) = next.or_else(|| find::<HtmlElement>(&saved, "summary")) {
            super::dom::focus(&next);
        }
    }
    leptos::task::spawn_local(async move {
        let _ = api::act::<IgnoredAny>("DELETE", &path).await;
    });
}

fn copy(saved: &Element, operator: &str) {
    let done = say(saved, "data-say-copied").replace("{{operator}}", operator);
    let promise = window().navigator().clipboard().write_text(operator);
    leptos::task::spawn_local(async move {
        if wasm_bindgen_futures::JsFuture::from(promise).await.is_ok() {
            toast::success(done);
        }
    });
}

/// The tag's next page takes the button's place, with a button of its own if there is one more.
fn more(page: &Element, event: &Event) {
    let Some(button) = target(event) else { return };
    let Some(path) = button.get_attribute("data-more") else { return };
    set_attr(&button, "disabled", Some(""));
    let page = page.clone();
    leptos::task::spawn_local(async move {
        let Ok(html) = api::part(&path).await else {
            set_attr(&button, "disabled", None);
            return;
        };
        let (Some(list), Some(next)) =
            (find::<Element>(&page, ".tg-posts"), build(&["<div>", &html, "</div>"].concat()))
        else {
            return;
        };
        let first = find::<HtmlElement>(&next, ".tg-posts > li a");
        if let Some(cards) = find::<Element>(&next, ".tg-posts") {
            while let Some(card) = cards.first_element_child() {
                let _ = list.append_child(&card);
            }
        }
        match find::<Element>(&next, "[data-more]") {
            Some(another) => {
                let _ = button.replace_with_with_node_1(&another);
            }
            None => button.remove(),
        }
        if let Some(first) = first {
            super::dom::focus(&first);
        }
    });
}

/// The nebula's painter (`components/explore/nebula/widget.ts`): asked for once the page is read and the browser is
/// idle. Still motion and a browser without WebGL keep the still sky, and nothing is fetched for them.
fn stage(root: &Element) {
    let Some(stage) = find::<Element>(root, "[data-nebula]") else { return };
    let src = say(&stage, "data-nebula");
    super::when_idle(move || {
        let still = document()
            .document_element()
            .is_some_and(|root| root.get_attribute("data-jelly-motion").as_deref() == Some("still"));
        let gl = document()
            .create_element("canvas")
            .ok()
            .and_then(|canvas| canvas.dyn_into::<web_sys::HtmlCanvasElement>().ok())
            .is_some_and(|canvas| canvas.get_context("webgl").ok().flatten().is_some());
        if still || !gl {
            set_attr(&stage, "data-nebula", Some("off"));
            return;
        }
        if let (Ok(script), Some(head)) = (document().create_element("script"), document().head()) {
            set_attr(&script, "type", Some("module"));
            set_attr(&script, "src", Some(&src));
            let _ = head.append_child(&script);
        }
    });
}

fn follow(button: Element, id: String) {
    let was = button.get_attribute("aria-pressed").as_deref() == Some("true");
    let show = |button: &Element, on: bool| {
        set_attr(button, "aria-pressed", Some(if on { "true" } else { "false" }));
        button.set_text_content(Some(&say(button, if on { "data-say-on" } else { "data-say-off" })));
    };
    show(&button, !was);
    set_attr(&button, "disabled", Some(""));
    leptos::task::spawn_local(async move {
        let path = ["/api/profile/", &id, "/follow"].concat();
        if api::send::<IgnoredAny>("POST", &path, &json!({})).await.is_err() {
            show(&button, was);
        }
        set_attr(&button, "disabled", None);
    });
}

/// Why a tag is trending, in a dialog of the browser's own: it holds the focus and Escape closes it.
fn why(root: Element, button: &Element, tag: String) {
    let Some(dialog) = build(
        r#"<dialog class="ex-why"><header><h2></h2><button type="button" data-slot="button" data-close class="min-h-11 min-w-11">&#215;</button></header><div aria-busy="true"></div></dialog>"#,
    ) else {
        return;
    };
    if let Some(title) = find::<Element>(&dialog, "h2") {
        title.set_text_content(Some(&say(button, "data-title")));
    }
    if let Some(close) = find::<Element>(&dialog, "[data-close]") {
        set_attr(&close, "aria-label", Some(&say(button, "data-say-close")));
    }
    let _ = root.append_child(&dialog);
    let Ok(dialog) = dialog.dyn_into::<web_sys::HtmlDialogElement>() else { return };
    let shut = dialog.clone();
    listen(&dialog, "click", false, move |event| {
        // The close button, the backdrop, or a link followed.
        let on = event.target().and_then(|t| t.dyn_into::<Element>().ok());
        if on.is_some_and(|on| on.tag_name() == "DIALOG" || on.closest("[data-close], a").ok().flatten().is_some()) {
            shut.close();
        }
    });
    let gone = dialog.clone();
    listen(&dialog, "close", false, move |_| gone.remove());
    let _ = dialog.show_modal();
    let failed = say(button, "data-say-failed");
    leptos::task::spawn_local(async move {
        let found = api::part(&["/api/rs/explore-why/", &tag].concat()).await;
        let Some(body) = find::<Element>(&dialog, "[aria-busy]") else { return };
        match found {
            Ok(html) => body.set_inner_html(&html),
            Err(_) => body.set_text_content(Some(&failed)),
        }
        set_attr(&body, "aria-busy", None);
    });
}

/// "Ask the feed": a question of the reader's own, answered from recent posts.
fn ask_feed(root: &Element, event: &Event) {
    let Some(panel) = find::<Element>(root, ".ex-askfeed") else { return };
    let asked = event.target().and_then(|t| t.dyn_into::<Element>().ok());
    if !asked.is_some_and(|form| panel.contains(Some(&form))) {
        return;
    }
    event.prevent_default();
    let question = find::<HtmlInputElement>(&panel, "input").map(|i| i.value().trim().to_owned()).unwrap_or_default();
    if question.chars().count() < 3 {
        return;
    }
    if let Some(old) = find::<Element>(&panel, ".ex-answer") {
        old.remove();
    }
    let Some(sheet) = build(r#"<div class="ex-answer" role="status"><strong class="t-label"></strong><p></p></div>"#)
    else {
        return;
    };
    if let Some(label) = find::<Element>(&sheet, "strong") {
        label.set_text_content(Some(&say(&panel, "data-say-label")));
    }
    let Some(words) = find::<Element>(&sheet, "p") else { return };
    words.set_text_content(Some(&say(&panel, "data-say-working")));
    let _ = panel.append_child(&sheet);
    leptos::task::spawn_local(async move {
        let found = api::send::<Answer>("POST", "/api/ai/ask-feed", &json!({ "question": question })).await;
        let text = match found {
            Ok(found) if found.source_count > 0 => {
                let t = use_t("feed");
                let (one, other) = ("Written from {{count}} post", "Written from {{count}} posts");
                let based = t.count("ai-read-posts", one, other, found.source_count);
                [&found.answer, "\n\n", &based].concat()
            }
            Ok(found) => found.answer,
            Err(_) => say(&panel, "data-say-failed"),
        };
        words.set_text_content(Some(&text));
    });
}
