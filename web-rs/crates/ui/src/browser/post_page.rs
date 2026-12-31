//! One post's own page (`pages/post.rs`): its back button, its reply fields, what can be done to a reply, and what is
//! asked for after it. After a reply is written, hidden, pinned or removed the server draws the list again.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use serde::de::IgnoredAny;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, HtmlElement, HtmlTextAreaElement, KeyboardEvent};

use super::compose::popover::{Menu, Popover};
use super::dom::{Listener, all, find, focus, set_attr};
use super::{api, lazy, listen, member, post, post_menu};
use crate::calc::count::count_of;
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::islands::dialogs::Confirm;
use crate::islands::menu::{Align, Side};
use crate::islands::toast;

const ROOT: &str = "[data-post-page]";
const MAX: usize = 500;
/// `CHAT_REACTION_EMOJIS`.
const REACTIONS: [&str; 6] = ["👍", "❤️", "😂", "😮", "😢", "🔥"];

thread_local! {
    static MENU: Popover = Popover::default();
    /// Replies already counted as seen.
    static SEEN: RefCell<HashSet<String>> = RefCell::default();
    /// A reply's translation: its words, and whether they are on show. Kept past a redraw.
    static SAID: RefCell<HashMap<String, (String, bool)>> = RefCell::default();
    static SENDING: Cell<bool> = const { Cell::new(false) };
}

fn root() -> Option<Element> {
    document().query_selector(ROOT).ok().flatten()
}

fn post_id() -> String {
    root().and_then(|root| root.get_attribute("data-post-page")).unwrap_or_default()
}

pub fn attach() {
    let Some(page) = root() else { return };
    listen(&page, "click", false, |event| click(&event));
    listen(&page, "input", false, |event| typed(&event));
    listen(&page, "keydown", false, key);
    listen(&page, "focusin", false, |event| {
        if let Some(field) = event.target().and_then(|t| t.dyn_into::<HtmlTextAreaElement>().ok()) {
            suggest(&field);
        }
    });
    if let Some(field) = document().active_element().and_then(|at| at.dyn_into::<HtmlTextAreaElement>().ok()) {
        suggest(&field);
    }
    listen(&page, "contextmenu", false, |event| react_menu(&event));
    for time in all::<Element>(&page, "time[data-full]") {
        full_date(&time);
    }
    if let Some(field) = find::<HtmlTextAreaElement>(&page, "#post-comment-input") {
        // What the browser kept in the field over a reload can be sent.
        count(field.as_ref());
    }
    if let Some(link) = find::<Element>(&page, "[data-signin]") {
        let at = window().location().pathname().unwrap_or_default();
        let href = link.get_attribute("href").unwrap_or_default();
        let to = [&href, "?callbackURL=", &String::from(js_sys::encode_uri_component(&at))].concat();
        set_attr(&link, "href", Some(&to));
    }
    seen(&page);
    gifs(&page);
    // Errors do not bubble: caught on the way down.
    listen(&page, "error", true, |event| {
        let Some(img) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if img.class_list().contains("post-reply__media")
            && let Some(link) = img.parent_element()
        {
            lost(&link);
        }
    });
    let id = String::from(js_sys::encode_uri_component(&post_id()));
    related(&page, id);
    author(&page);
}

/// `ChatMediaEmbed`: a GIF's page is asked for its picture. One that has none shows nothing.
fn gifs(within: &Element) {
    for place in all::<Element>(within, "[data-tenor]") {
        let Some(url) = place.get_attribute("data-tenor") else { continue };
        spawn_local(async move {
            #[derive(Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct Found {
                gif_url: Option<String>,
            }
            let asked = ["/api/oembed?url=", &String::from(js_sys::encode_uri_component(&url))].concat();
            let source = api::get::<Found>(&asked).await.ok().and_then(|found| found.gif_url);
            let Some(source) = source else { return place.remove() };
            let Some(link) = super::dom::build(
                "<a target=\"_blank\" rel=\"noopener noreferrer\" class=\"post-reply__link arrive\">\
                 <img class=\"post-reply__media\" alt=\"\" loading=\"lazy\" decoding=\"async\"></a>",
            ) else {
                return;
            };
            let _ = link.set_attribute("href", &url);
            set_attr(&link, "data-failed", place.get_attribute("data-failed").as_deref());
            if let Some(img) = link.first_element_child() {
                let _ = img.set_attribute("src", &source);
            }
            let _ = place.replace_with_with_node_1(&link);
        });
    }
}

fn lost(link: &Element) {
    let html =
        ["<div class=\"post-reply__lost\">", &markup(Icon::ImageOff, "h-3.5 w-3.5"), "<span></span></div>"].concat();
    let Some(said) = super::dom::build(&html) else { return };
    if let Some(words) = said.last_element_child() {
        words.set_text_content(link.get_attribute("data-failed").as_deref());
    }
    let _ = link.replace_with_with_node_1(&said);
}

/// The full time in the reader's own zone; the server wrote the day alone.
fn full_date(time: &Element) {
    let Some(at) = time.get_attribute("data-full") else { return };
    let language = document().document_element().and_then(|html| html.get_attribute("lang")).unwrap_or_default();
    let options = js_sys::Object::new();
    for (name, value) in
        [("month", "long"), ("day", "numeric"), ("year", "numeric"), ("hour", "numeric"), ("minute", "2-digit")]
    {
        let _ = js_sys::Reflect::set(&options, &name.into(), &value.into());
    }
    let date = js_sys::Date::new(&JsValue::from_str(&at));
    time.set_text_content(Some(&String::from(date.to_locale_string(&language, &options))));
}

fn related(page: &Element, id: String) {
    let Some(place) = find::<Element>(page, "[data-related]") else { return };
    spawn_local(async move {
        if let Ok(html) = api::part(&["/api/rs/post-related?id=", &id].concat()).await {
            place.set_inner_html(&html);
            rows_added(&place);
        }
    });
}

/// Tells `post.rs` about cards that came later.
pub(super) fn rows_added(within: &Element) {
    let init = web_sys::CustomEventInit::new();
    init.set_bubbles(true);
    if let Ok(event) = web_sys::CustomEvent::new_with_event_init_dict("rmh:rows", &init) {
        let _ = within.dispatch_event(&event);
    }
}

/// `AuthorRail`: beside the replies, or after them on a narrow screen.
fn author(page: &Element) {
    let Some(author) = page.get_attribute("data-author") else { return };
    let Some(holder) = find::<Element>(page, "[data-who]") else { return };
    let id = String::from(js_sys::encode_uri_component(&author));
    let page = page.clone();
    spawn_local(async move {
        let Ok(html) = api::part(&["/api/rs/post-author?id=", &id].concat()).await else { return };
        holder.set_inner_html(&html);
        // One person, one picture: the card here wears the post's.
        let face = find::<Element>(&page, "[data-focal] [data-slot=post-anatomy] > span a");
        if let (Some(face), Some(slot)) = (face, find::<Element>(&holder, ".post-author__face")) {
            slot.set_inner_html(&face.inner_html());
        }
    });
}

/// Follow or unfollow, drawn at once and taken back if refused.
fn follow(button: Element) {
    if member().is_none() {
        return post::go("/login");
    }
    if button.has_attribute("data-busy") {
        return;
    }
    let Some(id) = button.get_attribute("data-follow") else { return };
    swap(&button);
    let _ = button.set_attribute("data-busy", "");
    spawn_local(async move {
        let url = ["/api/profile/", &String::from(js_sys::encode_uri_component(&id)), "/follow"].concat();
        if api::send::<IgnoredAny>("POST", &url, &()).await.is_err() {
            swap(&button);
        }
        let _ = button.remove_attribute("data-busy");
    });
}

fn swap(button: &Element) {
    let other = button.get_attribute("data-other").unwrap_or_default();
    set_attr(button, "data-other", button.text_content().as_deref());
    button.set_text_content(Some(&other));
    let on = button.get_attribute("aria-pressed").as_deref() == Some("true");
    set_attr(button, "aria-pressed", Some(if on { "false" } else { "true" }));
}

/// Counts each reply as seen, once (`viewCommentApi`).
fn seen(page: &Element) {
    for reply in all::<Element>(page, "[data-reply]") {
        let Some(id) = reply.get_attribute("data-reply") else { continue };
        if !SEEN.with(|seen| seen.borrow_mut().insert(id.clone())) {
            continue;
        }
        let url = ["/api/rmharks/", &post_id(), "/comment/", &id, "/view"].concat();
        spawn_local(async move {
            let _ = api::send::<IgnoredAny>("POST", &url, &()).await;
        });
    }
}

struct Held {
    open: Vec<String>,
    focus: Option<String>,
}

/// Draws the replies and their count again, keeping the hidden groups that are open, and puts the focus on `on`.
fn redraw(on: Option<String>) {
    redraw_without(on, None);
}

fn redraw_without(on: Option<String>, gone: Option<String>) {
    let Some(page) = root() else { return };
    let Some(thread) = find::<Element>(&page, "[data-thread]") else { return };
    let id = String::from(js_sys::encode_uri_component(&post_id()));
    let kept = Held {
        open: all::<Element>(&thread, "[data-hidden-toggle][aria-expanded=true]")
            .iter()
            .filter_map(|button| button.get_attribute("aria-controls"))
            .collect(),
        focus: on,
    };
    spawn_local(async move {
        let gone = gone.map_or_else(String::new, |gone| ["&gone=", &gone].concat());
        let Ok(html) = api::part(&["/api/rs/post-replies?id=", &id, &gone].concat()).await else { return };
        let Some(fresh) = super::dom::build(&html) else { return };
        let _ = thread.replace_with_with_node_1(&fresh);
        gifs(&fresh);
        for controls in &kept.open {
            if let Some(button) = find::<Element>(&fresh, &["[aria-controls='", controls, "']"].concat()) {
                unfold(&button, true);
            }
        }
        let said = SAID.with(|said| said.borrow().clone());
        for (id, (words, shown)) in said {
            if let Some(reply) = reply_of(&id) {
                write_translation(&reply, &words, shown);
            }
        }
        seen(&fresh);
        if let Some(reply) = kept.focus.as_deref().and_then(reply_of) {
            focus(&reply);
        }
    });
}

fn reply_of(id: &str) -> Option<Element> {
    // An id is the server's own: letters and digits.
    find::<Element>(&root()?, &["[data-reply='", id, "']"].concat())
}

/// Moves the letter's count of replies by one.
fn bump(by: i64) {
    let Some(button) = root().and_then(|page| find::<Element>(&page, "[data-focal] [data-act=reply]")) else { return };
    // A withheld count has no number and stays unshown.
    let Some(before) = button.get_attribute("data-n").and_then(|n| n.parse::<i64>().ok()) else { return };
    let now = before.saturating_add(by).max(0).unsigned_abs();
    set_attr(&button, "data-n", Some(&now.to_string()));
    match (find::<Element>(&button, ".feed-action__count"), count_of(now)) {
        (Some(shown), Some(text)) => shown.set_text_content(Some(&text)),
        (Some(shown), None) => shown.remove(),
        (None, Some(text)) => {
            if let Ok(shown) = document().create_element("span") {
                let _ = shown.set_attribute("class", "feed-action__count");
                shown.set_text_content(Some(&text));
                let _ = button.append_child(&shown);
            }
        }
        (None, None) => {}
    }
}

pub fn to_field() {
    if let Some(field) = root().and_then(|page| find::<HtmlElement>(&page, "#post-comment-input")) {
        let _ = field.focus();
    }
}

/// The box a field, its count and its buttons are in.
fn form_of(element: &Element) -> Option<Element> {
    element.closest(".post-write, .post-nested").ok().flatten()
}

/// The count left, and whether there is something to send.
fn count(field: &Element) {
    let Some(form) = form_of(field) else { return };
    let value = field.unchecked_ref::<HtmlTextAreaElement>().value();
    // As JavaScript counts a string.
    let left = MAX as i64 - value.encode_utf16().count() as i64;
    if let Some(shown) = find::<Element>(&form, "[data-count]") {
        shown.set_text_content(Some(&left.to_string()));
        set_attr(&shown, "data-low", (left <= 20).then_some(""));
    }
    if let Some(send) = find::<Element>(&form, "[data-send]") {
        let off = value.trim().is_empty() || left < 0 || SENDING.get();
        set_attr(&send, "disabled", off.then_some(""));
    }
}

fn typed(event: &Event) {
    let Some(on) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    if on.class_list().contains("post-field") {
        count(&on);
        super::compose::grow_field(&on);
    }
}

/// `@name`, `#tag` and `:emoji` as they are typed in a reply field (`useInlineSuggestions`), as in the composer.
fn suggest(input: &HtmlTextAreaElement) {
    thread_local!(static WIRED: RefCell<Vec<(HtmlTextAreaElement, Vec<Listener>)>> = RefCell::default());
    if !input.class_list().contains("post-field") {
        return;
    }
    WIRED.with_borrow_mut(|wired| {
        // A reply field that was closed lets go of its listeners.
        wired.retain(|(field, _)| field.is_connected());
        if wired.iter().any(|(field, _)| field == input) {
            return;
        }
        let field = input.clone();
        let typed = Box::new(move |value: String| {
            if field.value() != value {
                field.set_value(&value);
            }
            count(field.as_ref());
            super::compose::grow_field(field.as_ref());
        });
        wired.push((input.clone(), super::compose::field::attach(input, typed, Box::new(|_| {}))));
    });
}

fn key(event: Event) {
    // A key the suggestions took is theirs.
    if event.default_prevented() {
        return;
    }
    let Some(on) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    if !on.class_list().contains("post-field") {
        return;
    }
    let event: KeyboardEvent = event.unchecked_into();
    if event.key() == "Enter" && (event.meta_key() || event.ctrl_key()) {
        event.prevent_default();
        if let Some(form) = form_of(&on) {
            send(form);
        }
    } else if event.key() == "Escape"
        && let Some(form) = on.closest(".post-nested").ok().flatten()
    {
        cancel(&form);
    }
}

fn click(event: &Event) {
    let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    let closest = |selector: &str| target.closest(selector).ok().flatten();
    if closest("[data-back]").is_some() {
        if let Ok(history) = window().history() {
            let _ = history.back();
        }
    } else if closest("[data-restore]").is_some() {
        moderate("rmhark", post_id(), true, String::new(), |_| {
            let _ = window().location().reload();
        });
    } else if let Some(button) = closest("[data-follow]") {
        follow(button);
    } else if let Some(button) = closest("[data-notes-open]") {
        if let Some(section) = button.next_element_sibling() {
            set_attr(&section, "hidden", None);
            button.remove();
            super::post_kinds::watch();
        }
    } else if let Some(button) = closest("[data-send]") {
        if let Some(form) = form_of(&button) {
            send(form);
        }
    } else if let Some(button) = closest("[data-cancel]") {
        if let Some(form) = form_of(&button) {
            cancel(&form);
        }
    } else if let Some(button) = closest("[data-generate]") {
        generate(button);
    } else if let Some(button) = closest("[data-emoji-open]") {
        emoji(button);
    } else if let Some(button) = closest("[data-gif]") {
        gif(button);
    } else if let Some(button) = closest("[data-hidden-toggle]") {
        let open = button.get_attribute("aria-expanded").as_deref() == Some("true");
        unfold(&button, !open);
    } else if let Some(button) = closest("[data-summarize]") {
        summarize(button);
    } else if let Some(reply) = closest("[data-reply]") {
        if let Some(chip) = closest("button[data-emoji]") {
            react(&reply, chip.get_attribute("data-emoji").unwrap_or_default());
        } else if let Some(button) = closest("button[data-act]") {
            press(&reply, button);
        } else if let Some(spoiler) = closest("[data-spoiler]") {
            let label = spoiler.get_attribute("data-spoiler");
            set_attr(&spoiler, "aria-label", label.as_deref());
            set_attr(&spoiler, "class", Some("rounded bg-site-surface px-0.5"));
            let _ = spoiler.remove_attribute("data-spoiler");
        }
    }
}

fn unfold(button: &Element, open: bool) {
    set_attr(button, "aria-expanded", Some(if open { "true" } else { "false" }));
    let Some(id) = button.get_attribute("aria-controls") else { return };
    if let Some(panel) = document().get_element_by_id(&id) {
        set_attr(&panel, "hidden", (!open).then_some(""));
    }
}

fn press(reply: &Element, button: Element) {
    let Some(id) = reply.get_attribute("data-reply") else { return };
    let at = [&post_id(), "/comment/", &id].concat();
    let t = use_t("feed");
    match button.get_attribute("data-act").as_deref() {
        Some("c-like") => {
            if member().is_none() {
                return post::prompt_sign_in(t.s("like-reply-sign-in", "Sign in to like replies."));
            }
            post::toggle(&button, at, "/like", true);
        }
        Some("c-repost") => post::toggle(&button, at, "/repost", true),
        Some("c-reply") => open_form(reply),
        Some("c-more") => menu(reply.clone(), button),
        _ => {}
    }
}

fn open_form(reply: &Element) {
    if let Some(open) = find::<Element>(reply, ".post-nested") {
        return cancel(&open);
    }
    let Some(page) = root() else { return };
    let Some(template) = find::<web_sys::HtmlTemplateElement>(&page, "template[data-nested]") else { return };
    let Some(form) = template.content().first_element_child().and_then(|f| f.clone_node_with_deep(true).ok()) else {
        return;
    };
    let _ = reply.append_child(&form);
    if let Some(field) = find::<HtmlElement>(form.unchecked_ref(), "textarea") {
        let _ = field.focus();
    }
}

fn cancel(form: &Element) {
    let back = form.closest("[data-reply]").ok().flatten();
    MENU.with(Popover::close);
    form.remove();
    if let Some(button) = back.and_then(|reply| find::<Element>(&reply, "[data-act=c-reply]")) {
        focus(&button);
    }
}

async fn agreed(question: Confirm) -> bool {
    match lazy::confirm(question).await {
        Ok(answer) => answer.await,
        Err(_) => false,
    }
}

#[derive(Deserialize)]
struct Written {
    id: String,
}

/// Posts what a field holds: a reply to the post, or to the reply the field is under.
fn send(form: Element) {
    if SENDING.get() {
        return;
    }
    let Some(field) = find::<HtmlTextAreaElement>(&form, "textarea") else { return };
    let content = field.value().trim().to_owned();
    if content.is_empty() || field.value().encode_utf16().count() > MAX {
        return;
    }
    let parent = form.closest("[data-reply]").ok().flatten().and_then(|r| r.get_attribute("data-reply"));
    let Some(button) = find::<Element>(&form, "[data-send]") else { return };
    SENDING.set(true);
    let label = button.text_content();
    button.set_text_content(button.get_attribute("data-busy-label").as_deref());
    count(field.as_ref());
    spawn_local(async move {
        let written = post_reply(&content, parent.as_deref()).await;
        SENDING.set(false);
        button.set_text_content(label.as_deref());
        if let Some(id) = written {
            bump(1);
            if parent.is_some() {
                form.remove();
                redraw(Some(id));
            } else {
                field.set_value("");
                super::compose::grow_field(field.as_ref());
                redraw(None);
                let _ = field.focus();
            }
        }
        count(field.as_ref());
    });
}

/// None when it was refused, or the writer chose to keep editing.
async fn post_reply(content: &str, parent: Option<&str>) -> Option<String> {
    let url = ["/api/rmharks/", &post_id(), "/comment"].concat();
    let mut confirmed = false;
    loop {
        let mut body = serde_json::json!({ "content": content, "confirmReconsider": confirmed });
        if let Some(parent) = parent {
            body["parentId"] = parent.into();
        }
        let sent = body.to_string();
        let json = [("Content-Type", "application/json")];
        let answer = api::raw("POST", &url, Some(sent.into()), &json, Some(30_000)).await;
        let failed = || use_t("feed").s("comment-failed", "Could not post your reply").to_owned();
        let Ok(answer) = answer else {
            toast::error(failed());
            return None;
        };
        if answer.ok() {
            return serde_json::from_value::<Written>(answer.body).ok().map(|w| w.id);
        }
        if answer.status == 409 && answer.body["code"] == "reconsider" && !confirmed {
            let t = use_t("f-safety");
            let ask = Confirm {
                title: t.s("reconsider-title", "Review this before posting?").into(),
                description: Some(
                    t.s(
                        "reconsider-body",
                        "This reply may come across as hostile to the person reading it. You can edit it, or post it as it is.",
                    )
                    .into(),
                ),
                confirm_label: Some(t.s("reconsider-post", "Post anyway").into()),
                cancel_label: Some(t.s("reconsider-edit", "Keep editing").into()),
                danger: false,
            };
            if !agreed(ask).await {
                return None;
            }
            confirmed = true;
            continue;
        }
        let said = answer.body["error"].as_str().filter(|_| answer.status == 403 || answer.status == 429);
        toast::error(said.map_or_else(failed, str::to_owned));
        return None;
    }
}

#[derive(Deserialize)]
struct Drafted {
    content: Option<String>,
}

fn generate(button: Element) {
    if button.has_attribute("data-busy") {
        return;
    }
    let Some(form) = form_of(&button) else { return };
    let Some(field) = find::<HtmlTextAreaElement>(&form, "textarea") else { return };
    let mut body = serde_json::json!({ "mode": "reply", "rmharkId": post_id(), "draft": field.value() });
    if let Some(id) = form.closest("[data-reply]").ok().flatten().and_then(|r| r.get_attribute("data-reply")) {
        body["parentId"] = id.into();
    }
    let _ = button.set_attribute("data-busy", "");
    spawn_local(async move {
        match api::post_within::<Drafted>("/api/rmharks/ai-generate", &body, 90_000).await {
            Ok(Drafted { content: Some(text) }) if !text.trim().is_empty() => {
                field.set_value(&text);
                super::compose::grow_field(field.as_ref());
                count(field.as_ref());
            }
            Ok(_) => {}
            Err(error) => {
                let failed = use_t("feed").s("ai-generate-failed", "Failed to generate");
                toast::error(error.message.unwrap_or_else(|| failed.to_owned()));
            }
        }
        let _ = button.remove_attribute("data-busy");
    });
}

/// Puts `text` where the caret is.
fn put(field: &HtmlTextAreaElement, text: &str) {
    let end = field.value().encode_utf16().count() as u32;
    let from = field.selection_start().ok().flatten().unwrap_or(end);
    let to = field.selection_end().ok().flatten().unwrap_or(from);
    let _ = field.set_range_text_with_start_and_end(text, from, to);
    let after = from + text.encode_utf16().count() as u32;
    let _ = field.set_selection_range(after, after);
    count(field.as_ref());
}

fn emoji(button: Element) {
    let Some(field) = form_of(&button).and_then(|form| find::<HtmlTextAreaElement>(&form, "textarea")) else { return };
    picker(&button, Side::Top, move |glyph| put(&field, &glyph));
}

/// The whole set of emoji by `anchor`.
fn picker(anchor: &Element, side: Side, chosen: impl Fn(String) + 'static) {
    let spec = Menu {
        role: "menu",
        label: use_t("feed").s("emoji-picker-open", "Add emoji"),
        class: "p-0",
        side,
        align: Align::End,
        focus: false,
    };
    let popover = MENU.with(Popover::clone);
    let Some(panel) = popover.open(anchor, &spec, r#"<div data-no-twemoji="true"></div>"#) else { return };
    super::emoji_table::warm();
    let Some(host) = panel.first_element_child() else { return };
    spawn_local(async move {
        let pick: Rc<dyn Fn(String)> = Rc::new(chosen);
        if let Ok(listeners) = lazy::emoji(host, pick).await {
            popover.listen(listeners);
        }
    });
}

fn gif(button: Element) {
    let Some(field) = form_of(&button).and_then(|form| find::<HtmlTextAreaElement>(&form, "textarea")) else { return };
    let popover = MENU.with(Popover::clone);
    super::compose::gif::pick_gif(&popover, &button, Side::Top, move |url, _| {
        let value = field.value();
        field.set_value(&if value.is_empty() { url } else { [&value, " ", &url].concat() });
        count(field.as_ref());
        let _ = field.focus();
    });
}

/// Opens a small menu by `trigger`; `chose` hears the `data-act` of the row pressed.
fn open_menu(trigger: &Element, label: &str, class: &str, html: &str, chose: impl Fn(String) + 'static) {
    let popover = MENU.with(Popover::clone);
    let spec = Menu { role: "menu", label, class, side: Side::Bottom, align: Align::Start, focus: true };
    let Some(panel) = popover.open(trigger, &spec, html) else { return };
    let held = popover.clone();
    popover.listen([super::dom::on(&panel, "click", move |event| {
        if let Some(act) = super::dom::act(&event) {
            event.stop_propagation();
            held.close();
            chose(act);
        }
    })]);
}

fn menu(reply: Element, trigger: Element) {
    let Some(id) = reply.get_attribute("data-reply") else { return };
    let t = use_t("feed");
    let mut rows = post_menu::row("likes", Some(Icon::Heart), t.s("liked-by", "Liked by"), false);
    rows += &post_menu::row("reposts", Some(Icon::Repeat), t.s("rermarkd-by", "reRMHark'd by"), false);
    let words = find::<Element>(&reply, ".post-reply__text").and_then(|p| p.text_content()).unwrap_or_default();
    if words.encode_utf16().count() > 8 {
        let label = match SAID.with(|said| said.borrow().get(&id).map(|(_, shown)| *shown)) {
            Some(true) => t.s("show-original", "Show original"),
            Some(false) => t.s("show-translation", "Show translation"),
            None => t.s("translate", "Translate"),
        };
        rows += &post_menu::row("translate", Some(Icon::Languages), label, false);
    }
    let hidden = reply.has_attribute("data-hidden");
    if reply.has_attribute("data-can-hide") {
        let words = use_t("f-feed-plus");
        rows += &if hidden {
            post_menu::row("hide", Some(Icon::Eye), words.s("reply-unhide", "Unhide reply"), false)
        } else {
            post_menu::row("hide", Some(Icon::EyeOff), words.s("reply-hide", "Hide reply"), false)
        };
    }
    let pinned = reply.has_attribute("data-pinned");
    if reply.has_attribute("data-can-pin") {
        let words = use_t("conversation-controls");
        rows += &if pinned {
            post_menu::row("pin", Some(Icon::PinOff), words.s("unpin-reply", "Unpin reply"), false)
        } else {
            post_menu::row("pin", Some(Icon::Pin), words.s("pin-reply", "Pin reply"), false)
        };
    }
    if reply.has_attribute("data-mine") {
        rows += &post_menu::row("delete", Some(Icon::Trash2), t.s("delete", "Delete"), true);
    }
    if reply.has_attribute("data-moderate") {
        rows += &post_menu::row("moderate", Some(Icon::ShieldAlert), t.s("moderate-reply", "Moderate"), true);
    }
    let label = t.s("more-options", "More options");
    let from = trigger.clone();
    open_menu(&trigger, label, "py-1.5 w-52", &rows, move |act| {
        let at = [&post_id(), "/comment/", &id].concat();
        match act.as_str() {
            "likes" => post_menu::reply_engaged(at, from.clone(), true),
            "reposts" => post_menu::reply_engaged(at, from.clone(), false),
            "translate" => translate_reply(reply.clone(), id.clone()),
            "hide" => hide(at, id.clone(), !hidden),
            "pin" => pin(id.clone(), pinned),
            "delete" => delete(at, id.clone()),
            "moderate" => {
                let words = reply.get_attribute("data-moderate").unwrap_or_default();
                let gone = id.clone();
                moderate("comment", id.clone(), false, words, move |action| {
                    if action == "remove" {
                        bump(-1);
                        redraw_without(None, Some(gone.clone()));
                    }
                });
            }
            _ => {}
        }
    });
}

/// The site admin's dialog, in the post menu's part.
fn moderate(kind: &'static str, id: String, removed: bool, words: String, done: impl Fn(&str) + 'static) {
    let subject = post_menu::Subject { kind, id, removed };
    spawn_local(async move {
        let _ = lazy::post_ask(lazy::PostAsk::Moderate(subject, words, Box::new(done))).await;
    });
}

fn hide(at: String, id: String, hidden: bool) {
    spawn_local(async move {
        let url = ["/api/rmharks/", &at, "/hide"].concat();
        let t = use_t("f-feed-plus");
        if api::send::<IgnoredAny>("POST", &url, &serde_json::json!({ "hidden": hidden })).await.is_ok() {
            toast::success(if hidden {
                t.s("reply-hidden", "Reply hidden. It is under \"Hidden replies\".")
            } else {
                t.s("reply-unhidden", "Reply is visible again")
            });
            redraw((!hidden).then_some(id));
        } else {
            toast::error(t.s("reply-hide-failed", "Could not update that reply"));
        }
    });
}

fn pin(id: String, pinned: bool) {
    spawn_local(async move {
        let url = ["/api/rmharks/", &post_id(), "/pin-reply"].concat();
        let t = use_t("conversation-controls");
        let answer = if pinned {
            api::act::<IgnoredAny>("DELETE", &url).await
        } else {
            api::send::<IgnoredAny>("PUT", &url, &serde_json::json!({ "commentId": id })).await
        };
        if answer.is_ok() {
            toast::success(if pinned {
                t.s("toast-unpinned", "Reply unpinned.")
            } else {
                t.s("toast-pinned", "Reply pinned to the top.")
            });
            redraw(Some(id));
        } else {
            toast::error(t.s("error-pin", "Could not update the pinned reply."));
        }
    });
}

fn delete(at: String, id: String) {
    spawn_local(async move {
        let t = use_t("feed");
        let ask = Confirm {
            title: t.s("delete-reply-confirm", "Delete this reply?").into(),
            description: None,
            confirm_label: None,
            cancel_label: None,
            danger: true,
        };
        if !agreed(ask).await {
            return;
        }
        if api::act::<IgnoredAny>("DELETE", &["/api/rmharks/", &at].concat()).await.is_ok() {
            bump(-1);
            redraw_without(None, Some(id));
        }
    });
}

#[derive(Deserialize)]
struct Translated {
    text: Option<String>,
}

/// `LOCALE_TO_LANGUAGE_NAME`.
fn language() -> &'static str {
    let code = document().document_element().and_then(|html| html.get_attribute("lang")).unwrap_or_default();
    match code.get(..2).unwrap_or_default() {
        "zh" => "Chinese",
        "ar" => "Arabic",
        "hi" => "Hindi",
        "es" => "Spanish",
        "fr" => "French",
        "pt" => "Portuguese",
        "ru" => "Russian",
        "ja" => "Japanese",
        _ => "English",
    }
}

fn write_translation(within: &Element, words: &str, shown: bool) {
    let Some(place) = find::<Element>(within, "[data-translated]") else { return };
    place.set_text_content(Some(words));
    set_attr(&place, "hidden", (!shown).then_some(""));
}

async fn translated(path: &str) -> Option<String> {
    let url = [path, "?to=", language()].concat();
    let answer = api::raw("GET", &url, None, &[], Some(90_000)).await.ok()?;
    serde_json::from_value::<Translated>(answer.body).ok()?.text.filter(|text| !text.is_empty())
}

fn translate_reply(reply: Element, id: String) {
    if let Some((words, shown)) = SAID.with(|said| said.borrow().get(&id).cloned()) {
        SAID.with(|said| said.borrow_mut().insert(id.clone(), (words.clone(), !shown)));
        return write_translation(&reply, &words, !shown);
    }
    spawn_local(async move {
        if let Some(words) = translated(&["/api/comments/", &id, "/translate"].concat()).await {
            write_translation(&reply, &words, true);
            SAID.with(|said| said.borrow_mut().insert(id, (words, true)));
        }
    });
}

/// The words of the post menu's translate row; None off the post's own page or where there is nothing to translate.
pub fn translate_label(card: &Element) -> Option<&'static str> {
    if !card.has_attribute("data-focal") {
        return None;
    }
    let words: String = all::<Element>(card, "[data-slot=post-main] > p[dir=auto], [data-slot=cw-wrap] p[dir=auto]")
        .iter()
        .filter_map(|p| p.text_content())
        .collect();
    if words.encode_utf16().count() <= 8 {
        return None;
    }
    let t = use_t("feed");
    Some(match find::<Element>(card, "[data-translated]") {
        Some(place) if place.has_attribute("hidden") => t.s("show-translation", "Show translation"),
        Some(_) => t.s("show-original", "Show original"),
        None => t.s("translate", "Translate"),
    })
}

pub fn translate_post(card: Element, id: String) {
    if let Some(place) = find::<Element>(&card, "[data-translated]") {
        return set_attr(&place, "hidden", (!place.has_attribute("hidden")).then_some(""));
    }
    spawn_local(async move {
        let t = use_t("feed");
        let Some(words) = translated(&["/api/rmharks/", &id, "/translate"].concat()).await else {
            toast::error(t.s("translate-error", "Could not translate this post."));
            return;
        };
        let texts = all::<Element>(&card, "[data-slot=post-main] > p[dir=auto], [data-slot=cw-wrap] p[dir=auto]");
        let Some(after) = texts.last() else { return };
        let Ok(place) = document().create_element("p") else { return };
        let _ = place.set_attribute("class", "post-reply__translated");
        let _ = place.set_attribute("data-translated", "");
        let _ = place.set_attribute("dir", "auto");
        place.set_text_content(Some(&words));
        let _ = after.after_with_node_1(&place);
    });
}

/// A right click or a long press on a reply offers the quick reactions.
fn react_menu(event: &Event) {
    let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    let closest = |selector: &str| target.closest(selector).ok().flatten();
    // A link, a field or selected words keep the browser's own menu.
    if closest("a, textarea, img").is_some()
        || window().get_selection().ok().flatten().is_some_and(|s| !s.is_collapsed())
    {
        return;
    }
    let Some(reply) = closest("[data-reply]") else { return };
    event.prevent_default();
    let rows: String = REACTIONS
        .iter()
        .map(|glyph| {
            [
                "<button type=\"button\" role=\"menuitem\" data-menu-item=\"\" class=\"post-emoji\" data-act=\"",
                glyph,
                "\">",
                glyph,
                "</button>",
            ]
            .concat()
        })
        .collect();
    let label = use_t("feed").s("reaction-more", "More emoji");
    let rows = [
        &rows,
        "<button type=\"button\" role=\"menuitem\" data-menu-item=\"\" class=\"post-emoji\" data-act=\"more\" aria-label=\"",
        &super::dom::esc(label),
        "\">",
        &markup(Icon::Plus, "h-5 w-5"),
        "</button>",
    ]
    .concat();
    let held = reply.clone();
    open_menu(&reply, label, "flex p-1", &rows, move |glyph| {
        if glyph != "more" {
            return react(&held, glyph);
        }
        let reply = held.clone();
        // After the small menu has gone.
        set_timeout(
            move || {
                let chosen = reply.clone();
                picker(&reply, Side::Top, move |glyph| react(&chosen, glyph));
            },
            Duration::ZERO,
        );
    });
}

fn react(reply: &Element, emoji: String) {
    let t = use_t("feed");
    if member().is_none() {
        return post::prompt_sign_in(t.s("react-sign-in", "Sign in to react."));
    }
    let Some(id) = reply.get_attribute("data-reply") else { return };
    let reply = reply.clone();
    spawn_local(async move {
        let url = ["/api/comments/", &id, "/react"].concat();
        if api::send::<IgnoredAny>("POST", &url, &serde_json::json!({ "emoji": emoji })).await.is_ok() {
            redraw(reply.contains(document().active_element().as_deref()).then_some(id));
        }
    });
}

#[derive(Deserialize)]
struct Summary {
    summary: Option<String>,
}

fn summarize(button: Element) {
    let Some(place) = button.parent_element() else { return };
    let said = |name: &str| button.get_attribute(name).unwrap_or_default();
    let (busy, short, off, failed) =
        (said("data-busy-label"), said("data-short"), said("data-off"), said("data-failed"));
    let paragraph = |place: &Element, words: &str| {
        place.set_inner_html(&["<p class=\"post-summary__said\">", &super::dom::esc(words), "</p>"].concat());
    };
    paragraph(&place, &busy);
    spawn_local(async move {
        let url = ["/api/rmharks/", &post_id(), "/summary"].concat();
        let words = match api::raw("GET", &url, None, &[], Some(90_000)).await {
            Ok(answer) if answer.ok() => {
                serde_json::from_value::<Summary>(answer.body).ok().and_then(|s| s.summary).unwrap_or(short)
            }
            Ok(answer) if answer.status == 503 => off,
            Ok(_) => short,
            Err(_) => failed,
        };
        paragraph(&place, &words);
    });
}
