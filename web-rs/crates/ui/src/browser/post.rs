//! What works on a post card the server drew (`ui/post/card.rs`): opening it, its covers, spoilers and links, like,
//! repost, reactions and share, and counting it as seen. Every listener is on the document, so posts added later are worked on too.
//!
//! The post's menu and picture viewer are parts of their own (`post_menu.rs`, `viewer.rs`).

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    Element, Event, HtmlTemplateElement, IntersectionObserver, IntersectionObserverEntry, IntersectionObserverInit,
    KeyboardEvent, MouseEvent, PointerEvent,
};

use super::dom::{all, esc, find, set_attr};
use super::lazy::PostAsk;
use super::{api, field, listen, member, post_kinds, post_links};
use crate::calc::count::count_of;
use crate::calc::twemoji;
use crate::i18n::use_t;
use crate::islands::toast::{self, Kind, Toast};

pub const CARD: &str = "article[data-feed-post]";
const MENU: &str = "article[data-feed-post] [data-act='menu']";
const PICTURE: &str = "article[data-feed-post] .feed-media__tile";

fn viewer_part(tile: Option<Element>) {
    spawn_local(async move {
        let _ = super::lazy::viewer(tile).await;
    });
}

fn ask_part(ask: PostAsk) {
    spawn_local(async move {
        let _ = super::lazy::post_ask(ask).await;
    });
}

fn menu_part(trigger: Option<Element>) {
    spawn_local(async move {
        let _ = super::lazy::post_menu(trigger).await;
    });
}

/// A press on one of these inside a card is that control's.
const CONTROL: &str = "a, button, [role='button'], form";

/// What only some posts carry: a poll to vote on, a code snippet, a vibe, a trade card.
const EXTRAS: &str = "[data-poll], [data-extra]";

fn extras() {
    if document().query_selector(EXTRAS).ok().flatten().is_some() {
        spawn_local(async {
            let _ = super::lazy::post_extras().await;
        });
    }
}

pub fn attach() {
    extras();
    listen(&document(), "click", false, |event| act(&event, false));
    listen(&document(), "keydown", false, |event| {
        let Some(key) = event.dyn_ref::<KeyboardEvent>().map(KeyboardEvent::key) else { return };
        if key == "Enter" || key == " " {
            act(&event, true);
        }
    });
    // A picture of an emoji that did not load gives its character back.
    listen(&document(), "error", true, |event| {
        let Some(img) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if img.class_list().contains("emoji")
            && let Some(glyph) = img.get_attribute("alt")
        {
            let _ = img.replace_with_with_str_1(&glyph);
        }
    });
    // The menu's code is fetched as soon as a trigger is pointed at or focused, and the viewer's at a picture.
    for event in ["pointerover", "focusin"] {
        listen(&document(), event, false, |event| {
            let on = event.target().and_then(|t| t.dyn_into::<Element>().ok());
            let Some(on) = on else { return };
            if on.closest(MENU).ok().flatten().is_some() {
                menu_part(None);
            } else if on.closest(PICTURE).ok().flatten().is_some() {
                viewer_part(None);
            }
        });
    }
    // Rows added later (the next page, another tab, a live post).
    listen(&document(), "rmh:rows", false, |event| {
        thread_local!(static NEW: RefCell<Vec<Element>> = const { RefCell::new(Vec::new()) });
        let Some(rows) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        let first = NEW.with_borrow_mut(|new| {
            new.push(rows);
            new.len() == 1
        });
        if !first {
            return;
        }
        // Before the next paint, for all that came together: the page is laid out for them once, not row by row.
        spawn_local(async {
            let new = NEW.take();
            super::feed_rows::added(&new);
            for rows in &new {
                count_views(rows);
                post_links::added(rows);
                super::post_gif::added(rows);
            }
            post_kinds::watch();
            super::post_polls::attach();
            extras();
        });
    });
    if let Some(page) = document().document_element() {
        count_views(&page);
    }
    reaction_triggers();
    post_links::attach();
    post_kinds::attach();
    super::post_polls::attach();
    super::post_gif::attach();
}

pub fn go(to: &str) {
    super::stay::go(to);
}

fn act(event: &Event, key: bool) {
    let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    let closest = |selector: &str| target.closest(selector).ok().flatten();
    if closest(CARD).is_none() {
        return;
    }
    if let Some(spoiler) = closest("[data-spoiler]") {
        event.prevent_default();
        reveal_spoiler(&spoiler);
    } else if let Some(button) = closest("[data-slot='cw-wrap'] button[aria-controls]") {
        // Enter and Space press a button themselves.
        if !key {
            cover(&button);
        }
    } else if let Some(button) = closest(".feed-media__reveal") {
        if !key && let Some(holder) = button.parent_element() {
            unpack(&holder);
        }
    } else if let Some(tile) = closest(".feed-media__tile") {
        if !key {
            // The row's own link to the post is under it.
            event.prevent_default();
            viewer_part(Some(tile));
        }
    } else if let Some(chip) = closest("button[data-emoji]") {
        if !key {
            react(&chip);
        }
    } else if let Some(button) = closest("button[data-act]") {
        if !key {
            press(&button);
        }
    } else if closest(CONTROL).is_none()
        && let Some(holder) = closest("[data-open]")
        && let Some(to) = holder.get_attribute("data-open")
        && (key || !selecting())
    {
        event.prevent_default();
        go(&to);
    }
}

fn selecting() -> bool {
    window().get_selection().ok().flatten().is_some_and(|selection| !String::from(selection.to_string()).is_empty())
}

fn reveal_spoiler(spoiler: &Element) {
    let label = spoiler.get_attribute("data-spoiler");
    set_attr(spoiler, "aria-label", label.as_deref());
    set_attr(spoiler, "class", Some("rounded bg-site-surface px-0.5"));
    let _ = spoiler.remove_attribute("data-spoiler");
}

/// Puts what a `<template>` held in the place of everything else in `holder`.
fn unpack(holder: &Element) {
    let Some(template) = find::<HtmlTemplateElement>(holder, ":scope > template") else { return };
    let Ok(content) = template.content().clone_node_with_deep(true) else { return };
    holder.set_inner_html("");
    let _ = holder.append_child(&content);
    extras();
}

/// Shows or covers again a warned post. Once shown it stays in the page, hidden.
fn cover(button: &Element) {
    let Some(region) = button.get_attribute("aria-controls").and_then(|id| document().get_element_by_id(&id)) else {
        return;
    };
    let show = button.get_attribute("aria-expanded").as_deref() != Some("true");
    if show && find::<Element>(&region, ":scope > template").is_some() {
        unpack(&region);
        // The post's own cover has been opened: the media under it is not asked about again.
        for reveal in all::<Element>(&region, ".feed-media__reveal") {
            if let Some(holder) = reveal.parent_element() {
                unpack(&holder);
            }
        }
    }
    set_attr(&region, "hidden", (!show).then_some(""));
    set_attr(button, "aria-expanded", Some(if show { "true" } else { "false" }));
    if let Some(label) = find::<Element>(button, "[data-slot='button-label']")
        && let Some(other) = button.get_attribute("data-other")
    {
        set_attr(button, "data-other", label.text_content().as_deref());
        label.set_text_content(Some(&other));
    }
}

fn press(button: &Element) {
    let Some(card) = button.closest(CARD).ok().flatten() else { return };
    let Some(id) = card.get_attribute("data-post") else { return };
    match button.get_attribute("data-act").as_deref() {
        Some("reply") if card.has_attribute("data-focal") => super::post_page::to_field(),
        Some("reply") => {
            if let Some(to) = address_of(&card) {
                go(&to);
            }
        }
        Some("unlock") => super::post_unlock::press(button, id),
        Some("history") => ask_part(PostAsk::History(id)),
        Some("menu") => menu_part(Some(button.clone())),
        Some("like") => toggle(button, id, "/like", true),
        // Repost, quote and the quotes, in a menu; a visitor is asked to sign in.
        Some("repost") if member().is_some() => menu_part(Some(button.clone())),
        Some("repost") => toggle(button, id, "/repost", false),
        Some("share") => {
            if let Some(to) = address_of(&card) {
                share(&to);
            }
        }
        _ => {}
    }
}

/// The post's page: a card opens it at a press anywhere, the home feed's row only through its link.
pub fn address_of(card: &Element) -> Option<String> {
    card.get_attribute("data-open").or_else(|| card.get_attribute("data-to"))
}

/// Draws a like or a repost as on or off and moves its count by one.
fn draw(button: &Element, on: bool, pressed: bool, count: Option<u64>) {
    set_attr(button, "data-on", on.then_some(""));
    // A repost says so in words too.
    if !pressed {
        // The first hidden words are the control's name.
        let said = all::<Element>(button, ".sr-only").into_iter().nth(1);
        match (said, on) {
            (Some(said), false) => said.remove(),
            (None, true) => {
                if let Ok(said) = document().create_element("span") {
                    let _ = said.set_attribute("class", "sr-only");
                    said.set_text_content(Some(use_t("feed").s("action-reposted", "Reposted")));
                    let _ = button.append_child(&said);
                }
            }
            _ => {}
        }
    }
    if pressed {
        set_attr(button, "aria-pressed", Some(if on { "true" } else { "false" }));
    }
    let Some(count) = count else { return };
    set_attr(button, "data-n", Some(&count.to_string()));
    let shown = find::<Element>(button, ".feed-action__count");
    match (shown, count_of(count)) {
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

/// `useSignInPrompt`: what needs an account says so, with the way in.
pub(super) fn prompt_sign_in(message: &'static str) {
    Toast::new(Kind::Error, message)
        .action(use_t("common").s("sign-in", "Sign in"), || {
            let location = window().location();
            let from = [location.pathname().unwrap_or_default(), location.search().unwrap_or_default()].concat();
            go(&["/login?callbackURL=", &String::from(js_sys::encode_uri_component(&from))].concat());
        })
        .show();
}

pub fn toggle(button: &Element, id: String, path: &'static str, pressed: bool) {
    if member().is_none() {
        let t = use_t("feed");
        prompt_sign_in(if path == "/like" {
            t.s("like-sign-in", "Sign in to like RMHarks.")
        } else {
            t.s("rermhark-sign-in", "Sign in to reRMHark.")
        });
        return;
    }
    // One at a time, as `useOptimisticAction` allows.
    if button.has_attribute("data-busy") {
        return;
    }
    let on = button.has_attribute("data-on");
    // A withheld count has no number on the button, and stays unshown.
    let before = button.get_attribute("data-n").and_then(|n| n.parse::<u64>().ok());
    let after = before.map(|n| if on { n.saturating_sub(1) } else { n + 1 });
    set_attr(button, "data-busy", Some(""));
    draw(button, !on, pressed, after);
    let button = button.clone();
    spawn_local(async move {
        let url = ["/api/rmharks/", &id, path].concat();
        if api::send::<serde::de::IgnoredAny>("POST", &url, &()).await.is_err() {
            draw(&button, on, pressed, before);
        }
        set_attr(&button, "data-busy", None);
    });
}

/// The system's share sheet where there is one, else the link is copied.
fn share(path: &str) {
    let url = [&window().location().origin().unwrap_or_default(), path].concat();
    let navigator: JsValue = window().navigator().into();
    let call = |holder: &JsValue, name: &str, with: &JsValue| {
        let function = field(holder, name).dyn_into::<js_sys::Function>().ok()?;
        function.call1(holder, with).ok()?.dyn_into::<js_sys::Promise>().ok()
    };
    let data = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&data, &"url".into(), &url.as_str().into());
    if let Some(promise) = call(&navigator, "share", &data) {
        // Closing the sheet rejects it: nothing went wrong.
        spawn_local(async move {
            let _ = JsFuture::from(promise).await;
        });
        return;
    }
    copy(&url);
}

/// Copies a link and says how it went.
pub fn copy(url: &str) {
    let clipboard = field(&window().navigator().into(), "clipboard");
    let write = field(&clipboard, "writeText").dyn_into::<js_sys::Function>().ok();
    let copied = write.and_then(|write| write.call1(&clipboard, &url.into()).ok()?.dyn_into::<js_sys::Promise>().ok());
    spawn_local(async move {
        let t = use_t("feed");
        let done = match copied {
            Some(promise) => JsFuture::from(promise).await.is_ok(),
            None => false,
        };
        if done {
            toast::success(t.s("post-link-copied", "Link copied"));
        } else {
            toast::error(t.s("post-link-copy-failed", "Could not copy the link"));
        }
    });
}

#[derive(serde::Serialize)]
struct Emoji<'a> {
    emoji: &'a str,
}

const CHIP: &str = "flex items-center gap-1 rounded-full border px-2 py-0.5 text-xs transition-colors ";

/// Draws a reaction chip as the reader's or not, with `count`; with none it is gone.
fn chip(button: &Element, mine: bool, count: u64) {
    set_attr(button, "aria-pressed", Some(if mine { "true" } else { "false" }));
    let look = if mine {
        "border-site-accent bg-site-accent/15 text-site-text"
    } else {
        "border-site-border text-site-text-muted hover:border-site-text-muted"
    };
    set_attr(button, "class", Some(&[CHIP, look].concat()));
    set_attr(button, "hidden", (count == 0).then_some(""));
    if let Some(shown) = find::<Element>(button, ".font-mono") {
        shown.set_text_content(Some(&count.to_string()));
    }
}

/// A press on a chip adds the reader's reaction or takes it back (`applyReactionToggle`). As in React a signed-out
/// press is refused by the server and undone.
fn react(button: &Element) {
    let Some(id) = button.closest(CARD).ok().flatten().and_then(|card| card.get_attribute("data-post")) else { return };
    let Some(emoji) = button.get_attribute("data-emoji") else { return };
    if button.has_attribute("data-busy") {
        return;
    }
    let mine = button.get_attribute("aria-pressed").as_deref() == Some("true");
    let count = find::<Element>(button, ".font-mono")
        .and_then(|shown| shown.text_content())
        .and_then(|text| text.parse::<u64>().ok())
        .unwrap_or(0);
    set_attr(button, "data-busy", Some(""));
    chip(button, !mine, if mine { count.saturating_sub(1) } else { count + 1 });
    let button = button.clone();
    spawn_local(async move {
        let url = ["/api/rmharks/", &id, "/react"].concat();
        if api::send::<serde::de::IgnoredAny>("POST", &url, &Emoji { emoji: &emoji }).await.is_err() {
            chip(&button, mine, count);
        }
        set_attr(&button, "data-busy", None);
    });
}

/// Right-click, or a finger held, on a card of a list opens the reactions (`useReactionTrigger`).
fn reaction_triggers() {
    /// Android says `contextmenu` for a held finger too.
    const APART: f64 = 300.0;
    const HELD: Duration = Duration::from_millis(500);
    thread_local!(static OPENED: Cell<f64> = const { Cell::new(f64::MIN) });
    // The press being timed: its timer and where it began.
    thread_local!(static PRESS: Cell<Option<(TimeoutHandle, i32, i32)>> = const { Cell::new(None) });
    thread_local!(static SWALLOW: Cell<bool> = const { Cell::new(false) });
    fn card_of(event: &Event) -> Option<Element> {
        let target = event.target()?.dyn_into::<Element>().ok()?;
        if target.closest("textarea, input, [contenteditable], [data-ballot]").ok().flatten().is_some() {
            return None;
        }
        let card = target.closest(CARD).ok().flatten()?;
        // A post on its own page has no reactions, nor does one that is gone.
        let open = !card.has_attribute("data-focal") && find::<Element>(&card, "[data-slot='post-menu']").is_some();
        open.then_some(card)
    }
    fn open(card: Element, x: i32, y: i32) {
        let now = js_sys::Date::now();
        if now - OPENED.get() < APART {
            return;
        }
        OPENED.set(now);
        ask_part(PostAsk::React(card, (x, y)));
    }
    fn drop_press() {
        if let Some((timer, ..)) = PRESS.take() {
            timer.clear();
        }
    }
    listen(&document(), "contextmenu", false, |event| {
        let Some(card) = card_of(&event) else { return };
        event.prevent_default();
        drop_press();
        let at: &MouseEvent = event.unchecked_ref();
        open(card, at.client_x(), at.client_y());
    });
    listen(&document(), "pointerdown", false, |event| {
        drop_press();
        SWALLOW.set(false);
        let pointer: &PointerEvent = event.unchecked_ref();
        if pointer.pointer_type() != "touch" || !pointer.is_primary() {
            return;
        }
        let Some(card) = card_of(&event) else { return };
        let (x, y) = (pointer.client_x(), pointer.client_y());
        let timer = set_timeout_with_handle(
            move || {
                PRESS.set(None);
                // Lifting the finger must not open the post.
                SWALLOW.set(true);
                open(card, x, y);
            },
            HELD,
        );
        PRESS.set(timer.ok().map(|timer| (timer, x, y)));
    });
    listen(&document(), "pointermove", false, |event| {
        let Some((timer, x, y)) = PRESS.get() else { return };
        let pointer: &PointerEvent = event.unchecked_ref();
        if (pointer.client_x() - x).abs() > 10 || (pointer.client_y() - y).abs() > 10 {
            timer.clear();
            PRESS.set(None);
        }
    });
    for end in ["pointerup", "pointercancel", "scroll"] {
        listen(&document(), end, true, |_| drop_press());
    }
    listen(&document(), "click", true, |event| {
        if SWALLOW.replace(false) {
            event.prevent_default();
            event.stop_propagation();
        }
    });
}

/// Adds the reader's `emoji` to a card, or takes it back where it is theirs. Its chip is there at once.
pub fn react_with(card: &Element, emoji: &str) {
    let chips = all::<Element>(card, "button[data-emoji]");
    if let Some(chip) = chips.iter().find(|chip| chip.get_attribute("data-emoji").as_deref() == Some(emoji)) {
        return react(chip);
    }
    let holder = chips.first().and_then(|chip| chip.parent_element()).or_else(|| {
        let actions = find::<Element>(card, "[data-slot='post-main'] > .feed-actions")?;
        let holder = document().create_element("div").ok()?;
        let _ = holder.set_attribute("class", "flex flex-wrap gap-1 mt-2");
        let _ = actions.before_with_node_1(&holder);
        Some(holder)
    });
    let (Some(holder), Ok(chip)) = (holder, document().create_element("button")) else { return };
    let _ = chip.set_attribute("type", "button");
    let _ = chip.set_attribute("data-emoji", emoji);
    let picture = match twemoji::file(emoji) {
        Some(file) => [
            r#"<img class="emoji" draggable="false" alt=""#,
            &esc(emoji),
            r#"" src=""#,
            twemoji::BASE,
            &file,
            r#".svg">"#,
        ]
        .concat(),
        None => esc(emoji),
    };
    chip.set_inner_html(
        &[r#"<span class="text-sm leading-none">"#, &picture, r#"</span><span class="font-mono">0</span>"#].concat(),
    );
    let _ = holder.append_child(&chip);
    react(&chip);
}

/// A post is seen when its card comes near the window, once a page.
fn count_views(root: &Element) {
    thread_local!(static SEEN: RefCell<HashSet<String>> = RefCell::default());
    let cards = all::<Element>(root, "article[data-feed-post]:not(.lq-post)");
    if cards.is_empty() {
        return;
    }
    let seen = Closure::<dyn FnMut(js_sys::Array, IntersectionObserver)>::new(
        |entries: js_sys::Array, observer: IntersectionObserver| {
            for entry in entries.iter() {
                let entry: IntersectionObserverEntry = entry.unchecked_into();
                if !entry.is_intersecting() {
                    continue;
                }
                let card = entry.target();
                observer.unobserve(&card);
                let Some(id) = card.get_attribute("data-post") else { continue };
                if SEEN.with(|seen| seen.borrow_mut().insert(id.clone())) {
                    spawn_local(async move {
                        let url = ["/api/rmharks/", &id, "/view"].concat();
                        let _ = api::send::<serde::de::IgnoredAny>("POST", &url, &()).await;
                    });
                }
            }
        },
    );
    let options = IntersectionObserverInit::new();
    options.set_root_margin("200px 0px");
    let Ok(observer) = IntersectionObserver::new_with_options(seen.into_js_value().unchecked_ref(), &options) else {
        return;
    };
    for card in cards {
        observer.observe(&card);
    }
}
