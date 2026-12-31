//! The admin publishing pages in the browser: what the desk's own script (`admin.rs`) does not do by itself. A release
//! note drafted, a cap granted, an album's pictures uploaded and put in order. The words are on the page.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    DragEvent, Element, Event, File, FileList, FormData, HtmlInputElement, HtmlTextAreaElement, KeyboardEvent,
    ProgressEvent, Url, XmlHttpRequest,
};

use super::dom::{all, esc, find, focus, set_attr};
use super::{admin, api, lazy, listen};
use crate::address::segment;
use crate::islands::dialogs::Prompt;
use crate::islands::toast;

pub fn attach() {
    let Ok(Some(desk)) = document().query_selector("[data-desk]") else { return };
    releases(&desk);
    grants(&desk);
    albums(&desk);
}

fn target(event: &Event) -> Option<Element> {
    event.target()?.dyn_into::<Element>().ok()
}

fn near(of: &Element, selector: &str) -> Option<Element> {
    of.closest(selector).ok().flatten()
}

fn attr(of: &Element, name: &str) -> String {
    of.get_attribute(name).unwrap_or_default()
}

fn value_of(of: &Element) -> String {
    of.dyn_ref::<HtmlInputElement>()
        .map(HtmlInputElement::value)
        .or_else(|| of.dyn_ref::<HtmlTextAreaElement>().map(HtmlTextAreaElement::value))
        .unwrap_or_default()
}

// ─── Release notes ──────────────────────────────────────────────────────

/// Buttons under `[data-needs]` wait for those fields to hold something.
fn needs(desk: &Element) {
    for group in all::<Element>(desk, "[data-needs]") {
        let missing = attr(&group, "data-needs").split(',').any(|name| {
            find::<Element>(&group, &["[name=", name, "]"].concat()).is_none_or(|f| value_of(&f).trim().is_empty())
        });
        for button in all::<Element>(&group, "[data-act-send]") {
            set_attr(&button, "disabled", missing.then_some(""));
        }
    }
}

fn releases(desk: &Element) {
    let heard = desk.clone();
    listen(desk, "input", false, move |event| {
        needs(&heard);
        let Some(field) = target(&event).filter(|f| f.has_attribute("data-prs")) else { return };
        let short = value_of(&field).trim().chars().count() < 10;
        if let Some(button) = near(&field, "[data-release-draft]").and_then(|s| find::<Element>(&s, "[data-draft]")) {
            set_attr(&button, "disabled", short.then_some(""));
        }
    });
    let heard = desk.clone();
    listen(desk, "click", false, move |event| {
        let Some(button) = target(&event).and_then(|t| near(&t, "[data-draft]")) else { return };
        let Some(section) = near(&button, "[data-release-draft]") else { return };
        let Some(prs) = find::<Element>(&section, "[data-prs]") else { return };
        set_attr(&button, "disabled", Some(""));
        let failed = attr(&section, "data-failed");
        let desk = heard.clone();
        spawn_local(async move {
            let sent = json!({ "prs": value_of(&prs) });
            match api::post_within::<Value>("/api/admin/release-notes/draft", &sent, 60_000).await {
                Ok(answer) => {
                    for (name, key) in [("title", "title"), ("body", "body")] {
                        let words = answer["draft"][key].as_str().unwrap_or_default();
                        if let Some(field) = find::<Element>(&desk, &["[data-needs] [name=", name, "]"].concat()) {
                            if let Some(input) = field.dyn_ref::<HtmlInputElement>() {
                                input.set_value(words);
                            } else if let Some(area) = field.dyn_ref::<HtmlTextAreaElement>() {
                                area.set_value(words);
                            }
                        }
                    }
                    needs(&desk);
                }
                Err(error) => {
                    toast::error(error.message.filter(|m| !m.is_empty() && error.status != 0).unwrap_or(failed));
                }
            }
            set_attr(&button, "disabled", None);
        });
    });
}

// ─── Upload appeals ─────────────────────────────────────────────────────

fn grants(desk: &Element) {
    let heard = desk.clone();
    listen(desk, "click", false, move |event| {
        let Some(button) = target(&event).and_then(|t| near(&t, "[data-grant]")) else { return };
        let Some(list) = near(&button, "[data-grants]") else { return };
        let id = attr(&button, "data-grant");
        let total = attr(&button, "data-total");
        let desk = heard.clone();
        spawn_local(async move {
            let prompt = Prompt { title: attr(&list, "data-ask"), initial_value: total, ..Prompt::default() };
            let Ok(asked) = lazy::prompt(prompt).await else { return };
            let Some(typed) = asked.await else { return };
            let Some(cap) = typed.trim().parse::<f64>().ok().filter(|n| n.is_finite() && *n >= 1.0) else {
                toast::error(attr(&list, "data-invalid"));
                return;
            };
            let cap = cap.floor() as i64;
            set_attr(&button, "disabled", Some(""));
            let sent = json!({ "id": id, "approve": true, "grantedTotal": cap });
            match api::send::<Value>("POST", "/api/admin/library/quota-requests", &sent).await {
                Ok(_) => {
                    toast::success(attr(&list, "data-done").replace("{{total}}", &cap.to_string()));
                    admin::draw_again(desk);
                }
                Err(error) => {
                    let said = error.message.filter(|m| !m.is_empty() && error.status != 0);
                    toast::error(said.unwrap_or_else(|| attr(&list, "data-failed")));
                    set_attr(&button, "disabled", None);
                }
            }
        });
    });
}

// ─── Albums ─────────────────────────────────────────────────────────────

const AT_ONCE: usize = 3;
const ATTEMPTS: u32 = 4;
const BACKOFF_MS: [i32; 3] = [800, 2000, 4500];
const MAX_IMAGE: f64 = 64.0 * 1024.0 * 1024.0;
const MAX_VIDEO: f64 = 1024.0 * 1024.0 * 1024.0;

#[derive(Clone, Copy, PartialEq)]
enum State {
    Queued,
    Sending,
    Done,
    Failed,
}

struct Item {
    id: String,
    file: File,
    video: bool,
    preview: Option<String>,
    state: State,
    /// Why it failed, or that it is being tried again.
    said: String,
    permanent: bool,
}

#[derive(Default)]
struct Queue {
    items: RefCell<Vec<Item>>,
    lanes: Cell<usize>,
}

fn albums(desk: &Element) {
    order(desk);
    let queue = Rc::new(Queue::default());
    {
        let queue = queue.clone();
        let desk = desk.clone();
        listen(&desk.clone(), "change", false, move |event| {
            let Some(input) = target(&event).and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else { return };
            if !input.has_attribute("data-upload-input") {
                return;
            }
            if let Some(files) = input.files() {
                add(&desk, &queue, &files);
            }
            input.set_value("");
        });
    }
    for name in ["dragover", "dragleave", "drop"] {
        let queue = queue.clone();
        let desk = desk.clone();
        listen(&desk.clone(), name, false, move |event| {
            let Some(zone) = target(&event).and_then(|t| near(&t, ".pb-drop__zone")) else { return };
            event.prevent_default();
            set_attr(&zone, "data-over", (event.type_() == "dragover").then_some(""));
            if event.type_() == "drop"
                && let Some(files) = event.unchecked_ref::<DragEvent>().data_transfer().and_then(|d| d.files())
            {
                add(&desk, &queue, &files);
            }
        });
    }
    let heard = desk.clone();
    listen(desk, "click", false, move |event| {
        let Some(at) = target(&event) else { return };
        if near(&at, "[data-queue-clear]").is_some() {
            let gone: Vec<String> =
                queue.items.borrow().iter().filter(|i| i.state == State::Done).map(|i| i.id.clone()).collect();
            for id in gone {
                drop_item(&queue, &id);
            }
            draw_queue(&heard, &queue);
        } else if let Some(button) = near(&at, "[data-item-remove]") {
            drop_item(&queue, &attr(&button, "data-item-remove"));
            draw_queue(&heard, &queue);
        } else if let Some(button) = near(&at, "[data-item-retry]") {
            let id = attr(&button, "data-item-retry");
            if let Some(item) = queue.items.borrow_mut().iter_mut().find(|i| i.id == id) {
                item.state = State::Queued;
                item.said = String::new();
                item.permanent = false;
            }
            draw_queue(&heard, &queue);
            run(&heard, &queue);
        }
    });
}

fn drop_item(queue: &Queue, id: &str) {
    let mut items = queue.items.borrow_mut();
    if let Some(at) = items.iter().position(|i| i.id == id) {
        let item = items.remove(at);
        if let Some(url) = item.preview {
            let _ = Url::revoke_object_url(&url);
        }
    }
}

fn extension(name: &str) -> String {
    name.rsplit_once('.').map_or_else(String::new, |(_, e)| e.to_ascii_lowercase())
}

fn add(desk: &Element, queue: &Rc<Queue>, files: &FileList) {
    let Some(host) = find::<Element>(desk, "[data-uploader]") else { return };
    for at in 0..files.length() {
        let Some(file) = files.get(at) else { continue };
        let kind = file.type_();
        let ext = extension(&file.name());
        let video =
            kind.starts_with("video/") || ["mp4", "mov", "webm", "m4v", "avi", "mkv", "m2ts"].contains(&ext.as_str());
        let image = kind.starts_with("image/")
            || ["jpg", "jpeg", "png", "webp", "gif", "avif", "heic", "heif", "tif", "tiff", "bmp"]
                .contains(&ext.as_str());
        let problem = if !video && !image {
            Some("data-unsupported")
        } else if video && file.size() > MAX_VIDEO {
            Some("data-video-big")
        } else if !video && file.size() > MAX_IMAGE {
            Some("data-image-big")
        } else {
            None
        };
        let preview = (image && problem.is_none()).then(|| Url::create_object_url_with_blob(&file).ok()).flatten();
        // Stable across retries, so the server takes a file once.
        let id = format!("{:x}{:x}", js_sys::Date::now() as u64, (js_sys::Math::random() * 1e15) as u64);
        queue.items.borrow_mut().push(Item {
            id,
            video,
            preview,
            state: if problem.is_some() { State::Failed } else { State::Queued },
            said: problem.map(|p| attr(&host, p)).unwrap_or_default(),
            permanent: problem.is_some(),
            file,
        });
    }
    draw_queue(desk, queue);
    run(desk, queue);
}

fn row(host: &Element, item: &Item) -> String {
    let state = match item.state {
        State::Queued => attr(host, "data-queued"),
        State::Sending if !item.said.is_empty() => item.said.clone(),
        State::Sending => attr(host, "data-uploading").replace("{{percent}}", "0"),
        State::Done => ["✓ ", &attr(host, "data-added")].concat(),
        State::Failed => ["✕ ", &item.said].concat(),
    };
    let size = item.file.size();
    let size = if size < 1_048_576.0 {
        format!("{} KB", (size / 1024.0).round().max(1.0))
    } else {
        format!("{:.1} MB", size / 1_048_576.0)
    };
    let art = match &item.preview {
        Some(url) => ["<img alt=\"\" src=\"", &esc(url), "\">"].concat(),
        None => format!("<span class=\"pb-nocover\">{}</span>", if item.video { "▶" } else { "•" }),
    };
    let retry = if item.state == State::Failed && !item.permanent {
        [
            "<button type=\"button\" class=\"dk-btn\" data-item-retry=\"",
            &item.id,
            "\">",
            &esc(&attr(host, "data-retry")),
            "</button>",
        ]
        .concat()
    } else {
        String::new()
    };
    let remove = if item.state != State::Sending {
        let words = esc(&attr(host, "data-remove"));
        [
            "<button type=\"button\" class=\"dk-btn dk-btn--quiet\" data-item-remove=\"",
            &item.id,
            "\" aria-label=\"",
            &words,
            "\" title=\"",
            &words,
            "\">✕</button>",
        ]
        .concat()
    } else {
        String::new()
    };
    [
        "<li data-item=\"",
        &item.id,
        "\"><span class=\"pb-thumb\">",
        &art,
        "</span><div class=\"dk-rows__what\"><p>",
        &esc(&item.file.name()),
        "</p><p class=\"dk-note\">",
        &size,
        " · <span data-state>",
        &esc(&state),
        "</span></p></div>",
        &retry,
        &remove,
        "</li>",
    ]
    .concat()
}

fn draw_queue(desk: &Element, queue: &Queue) {
    let Some(host) = find::<Element>(desk, "[data-uploader]") else { return };
    let items = queue.items.borrow();
    if let Some(at) = find::<Element>(&host, "[data-queue]") {
        set_attr(&at, "hidden", items.is_empty().then_some(""));
    }
    let done = items.iter().filter(|i| i.state == State::Done).count();
    let failed = items.iter().filter(|i| i.state == State::Failed).count();
    let busy = items.iter().any(|i| matches!(i.state, State::Queued | State::Sending));
    let total = items.len();
    let mut count = attr(&host, if busy { "data-busy-count" } else { "data-done-count" })
        .replace("{{done}}", &done.to_string())
        .replace("{{total}}", &total.to_string());
    if !busy && failed > 0 {
        count.push_str(", ");
        count.push_str(&attr(&host, "data-failed-count").replace("{{failed}}", &failed.to_string()));
    }
    if let Some(at) = find::<Element>(&host, "[data-queue-count]") {
        at.set_text_content(Some(&count));
    }
    if let Some(bar) = find::<Element>(&host, "[data-queue-bar]") {
        set_attr(&bar, "value", Some(&(done * 100 / total.max(1)).to_string()));
    }
    if let Some(clear) = find::<Element>(&host, "[data-queue-clear]") {
        set_attr(&clear, "hidden", (busy || done == 0).then_some(""));
    }
    if let Some(list) = find::<Element>(&host, "[data-queue-rows]") {
        list.set_inner_html(&items.iter().map(|i| row(&host, i)).collect::<String>());
    }
}

/// A row's state line alone, so a moving figure does not rebuild the list.
fn say(desk: &Element, id: &str, words: &str) {
    let selector = ["[data-item=\"", id, "\"] [data-state]"].concat();
    if let Some(at) = find::<Element>(desk, &selector) {
        at.set_text_content(Some(words));
    }
}

/// Up to three lanes, each taking the next queued file until none is left.
fn run(desk: &Element, queue: &Rc<Queue>) {
    let waiting = queue.items.borrow().iter().filter(|i| i.state == State::Queued).count();
    for _ in queue.lanes.get()..AT_ONCE.min(queue.lanes.get() + waiting) {
        queue.lanes.set(queue.lanes.get() + 1);
        let desk = desk.clone();
        let queue = queue.clone();
        spawn_local(async move {
            loop {
                let next = queue.items.borrow_mut().iter_mut().find(|i| i.state == State::Queued).map(|i| {
                    i.state = State::Sending;
                    i.said = String::new();
                    (i.id.clone(), i.file.clone())
                });
                let Some((id, file)) = next else { break };
                draw_queue(&desk, &queue);
                upload(&desk, &queue, &id, &file).await;
                draw_queue(&desk, &queue);
            }
            queue.lanes.set(queue.lanes.get() - 1);
        });
    }
}

/// The server's words that no second try would change.
fn hopeless(message: &str) -> bool {
    let m = message.to_ascii_lowercase();
    ["unsupported", "too large", "not found", "unauthor", "invalid", "no files"].iter().any(|w| m.contains(w))
}

async fn upload(desk: &Element, queue: &Queue, id: &str, file: &File) {
    let Some(host) = find::<Element>(desk, "[data-uploader]") else { return };
    let path = ["/api/admin/albums/", &segment(&attr(&host, "data-uploader")), "/slides"].concat();
    for attempt in 1..=ATTEMPTS {
        let (ok, retry, message) = match once(desk, &host, &path, id, file, attempt).await {
            Some((status, body)) if (200..300).contains(&status) => {
                if body["created"].as_array().is_some_and(|c| !c.is_empty()) {
                    (true, false, String::new())
                } else {
                    let said = body["errors"][0]["error"].as_str().unwrap_or_default().to_owned();
                    let retry = !hopeless(&said);
                    let said = if said.is_empty() { attr(&host, "data-failed") } else { said };
                    (false, retry, said)
                }
            }
            Some((status, _)) if status == 429 || status >= 500 => {
                (false, true, format!("{} ({status})", attr(&host, "data-failed")))
            }
            Some((status, body)) => {
                let said = body["error"]
                    .as_str()
                    .map_or_else(|| format!("{} ({status})", attr(&host, "data-failed")), str::to_owned);
                (false, false, said)
            }
            None => (false, true, attr(&host, "data-network")),
        };
        let last = !retry || attempt >= ATTEMPTS;
        if let Some(item) = queue.items.borrow_mut().iter_mut().find(|i| i.id == id) {
            if ok {
                item.state = State::Done;
                item.said = String::new();
            } else if last {
                item.state = State::Failed;
                item.said = message.clone();
                item.permanent = !retry;
            } else {
                item.said = message;
            }
        }
        if ok {
            fresh_slides(desk).await;
        }
        if ok || last {
            return;
        }
        let ms = BACKOFF_MS[(attempt as usize - 1).min(BACKOFF_MS.len() - 1)];
        let wait = js_sys::Promise::new(&mut |done, _| {
            let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(&done, ms);
        });
        let _ = JsFuture::from(wait).await;
    }
}

/// One POST with its progress told (`fetch` cannot tell it). None when the network failed.
async fn once(desk: &Element, host: &Element, path: &str, id: &str, file: &File, attempt: u32) -> Option<(u16, Value)> {
    let form = FormData::new().ok()?;
    form.append_with_blob_and_filename("files", file, &file.name()).ok()?;
    form.append_with_str("uploadKey", id).ok()?;
    let request = XmlHttpRequest::new().ok()?;
    request.open_with_async("POST", path, true).ok()?;
    let words = if attempt > 1 {
        attr(host, "data-retrying")
            .replace("{{n}}", &(attempt - 1).to_string())
            .replace("{{max}}", &(ATTEMPTS - 1).to_string())
    } else {
        attr(host, "data-uploading")
    };
    let processing = attr(host, "data-processing");
    let (desk, id) = (desk.clone(), id.to_owned());
    let progress = Closure::<dyn FnMut(ProgressEvent)>::new(move |event: ProgressEvent| {
        if !event.length_computable() {
            return;
        }
        let part = event.loaded() / event.total();
        if part >= 1.0 {
            say(&desk, &id, &processing);
        } else {
            say(&desk, &id, &words.replace("{{percent}}", &((part * 100.0).round() as u32).to_string()));
        }
    });
    request.upload().ok()?.set_onprogress(Some(progress.as_ref().unchecked_ref()));
    let ended = js_sys::Promise::new(&mut |done, _| {
        request.set_onloadend(Some(&done));
    });
    request.send_with_opt_form_data(Some(&form)).ok()?;
    let _ = JsFuture::from(ended).await;
    drop(progress);
    let status = request.status().ok().filter(|s| *s > 0)?;
    let text = request.response_text().ok().flatten().unwrap_or_default();
    Some((status, serde_json::from_str(&text).unwrap_or_default()))
}

/// The pictures as the server has them now; the queue above stays.
async fn fresh_slides(desk: &Element) {
    let path = window().location().pathname().unwrap_or_default();
    let Some(fresh) = super::dom::served(&path).await else { return };
    let Ok(Some(new)) = fresh.query_selector("[data-slides]") else { return };
    if let Some(old) = find::<Element>(desk, "[data-slides]") {
        old.set_inner_html(&new.inner_html());
    }
}

fn save_order(desk: &Element, list: Element) {
    let ids: Vec<String> = all::<Element>(&list, "[data-slide]").iter().map(|s| attr(s, "data-slide")).collect();
    let path = ["/api/admin/albums/", &segment(&attr(&list, "data-reorder")), "/reorder"].concat();
    let failed = attr(&list, "data-failed");
    let desk = desk.clone();
    spawn_local(async move {
        if api::send::<Value>("POST", &path, &json!({ "ids": ids })).await.is_err() {
            toast::error(failed);
            fresh_slides(&desk).await;
        }
    });
}

/// Dragged, or moved with the arrow keys.
fn order(desk: &Element) {
    let held: Rc<RefCell<Option<Element>>> = Rc::default();
    for name in ["dragstart", "dragover", "drop", "dragend"] {
        let held = held.clone();
        let desk = desk.clone();
        listen(&desk.clone(), name, false, move |event| {
            let tile = target(&event).and_then(|t| near(&t, "[data-slide]"));
            match event.type_().as_str() {
                "dragstart" => {
                    if let Some(tile) = tile {
                        set_attr(&tile, "data-dragged", Some(""));
                        // Firefox starts no drag without data.
                        if let Some(data) = event.unchecked_ref::<DragEvent>().data_transfer() {
                            let _ = data.set_data("text/plain", &attr(&tile, "data-slide"));
                        }
                        *held.borrow_mut() = Some(tile);
                    }
                }
                "dragover" => {
                    if tile.is_some() && held.borrow().is_some() {
                        event.prevent_default();
                    }
                }
                "drop" => {
                    let (Some(tile), Some(moved)) = (tile, held.borrow().clone()) else { return };
                    event.prevent_default();
                    let Some(list) = tile.parent_element() else { return };
                    if moved == tile || moved.parent_element().as_ref() != Some(&list) {
                        return;
                    }
                    let tiles = all::<Element>(&list, "[data-slide]");
                    let at = |of: &Element| tiles.iter().position(|t| t == of);
                    let place = if at(&moved) < at(&tile) { tile.next_sibling() } else { Some(tile.clone().into()) };
                    let _ = list.insert_before(&moved, place.as_ref());
                    save_order(&desk, list);
                }
                _ => {
                    if let Some(moved) = held.borrow_mut().take() {
                        set_attr(&moved, "data-dragged", None);
                    }
                }
            }
        });
    }
    let heard = desk.clone();
    listen(desk, "keydown", false, move |event| {
        let Some(tile) = target(&event).filter(|t| t.has_attribute("data-slide")) else { return };
        let key = event.unchecked_ref::<KeyboardEvent>().key();
        let rtl = document().document_element().is_some_and(|r| r.get_attribute("dir").as_deref() == Some("rtl"));
        let back = if rtl { "ArrowRight" } else { "ArrowLeft" };
        let on = if rtl { "ArrowLeft" } else { "ArrowRight" };
        let Some(list) = tile.parent_element() else { return };
        let place = if key == back {
            tile.previous_element_sibling().map(web_sys::Node::from)
        } else if key == on {
            tile.next_element_sibling().and_then(|next| next.next_sibling())
        } else {
            return;
        };
        event.prevent_default();
        if key == back && place.is_none() || key == on && tile.next_element_sibling().is_none() {
            return;
        }
        let _ = list.insert_before(&tile, place.as_ref());
        focus(&tile);
        save_order(&heard, list);
    });
}
