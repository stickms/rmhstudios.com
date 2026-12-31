//! A post's "..." menu and what it opens (`components/feed/RMHarkOverflowMenu.tsx`). A part of its own, fetched when
//! a trigger is first pointed at or focused.

use std::cell::RefCell;
use std::rc::Rc;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{CustomEvent, CustomEventInit, Element, HtmlElement, HtmlInputElement, HtmlTextAreaElement};

use super::compose::popover::{Menu, Popover};
use super::dom::{self, all, esc, find, set_attr};
use super::post::{CARD, copy, go};
use super::{api, field, member, menu};
use crate::dates::{Moment, ago};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::islands::dialog::{self, Dialog, Look};
use crate::islands::dialogs::{Confirm, confirm};
use crate::islands::menu::{Align, Side};
use crate::islands::toast::{self, Kind, Toast};
use crate::ui::button::{DEFAULT, GHOST, html};

mod edit;
mod moderate;
pub use moderate::{Subject, show as moderate};
mod more;
pub(super) use more::{heading, refusal, refused, remind};
mod owner;
mod share;

const ROW: &str = "relative flex w-full min-h-9 pointer-coarse:min-h-11 cursor-pointer select-none items-center \
    gap-2.5 rounded-none px-3 py-2 text-start text-sm outline-none transition-colors duration-(--m1) ease-[ease] \
    hover:bg-site-bg-subtle focus-visible:bg-site-bg-subtle disabled:pointer-events-none disabled:opacity-50 \
    aria-disabled:pointer-events-none aria-disabled:opacity-50";
const LINE: &str = r#"<div role="separator" aria-orientation="horizontal" class="my-1 h-px bg-site-border"></div>"#;

thread_local!(static OPEN: RefCell<Option<(menu::Open, HtmlElement)>> = const { RefCell::new(None) });
thread_local!(static REACT: Popover = Popover::default());

/// What a row needs to know of its post, from the card the server drew.
#[derive(Clone)]
struct Post {
    card: Element,
    trigger: Element,
    id: String,
    author: String,
    name: String,
    /// The post's own address.
    to: String,
}

fn close() {
    if let Some((held, panel)) = OPEN.with(|open| open.borrow_mut().take()) {
        // Gone from the page before `held` hands focus back.
        panel.remove();
        drop(held);
        for trigger in document()
            .document_element()
            .map(|page| all::<Element>(&page, "[data-act='menu'], [data-act='repost']"))
            .unwrap_or_default()
        {
            set_attr(&trigger, "aria-expanded", Some("false"));
        }
    }
}

/// One row: `act` is what a press does.
pub(super) fn row(act: &str, icon: Option<Icon>, label: &str, danger: bool) -> String {
    let (tone, ink) = if danger { ("danger", " text-site-danger") } else { ("default", " text-site-text") };
    let icon = icon.map(|icon| {
        let ink = if danger { "h-4 w-4 shrink-0 text-site-danger" } else { "h-4 w-4 shrink-0 text-site-text-muted" };
        markup(icon, ink)
    });
    [
        r#"<button data-menu-item="" data-slot="menu-item" data-tone=""#,
        tone,
        r#"" role="menuitem" type="button" data-act=""#,
        act,
        r#"" class=""#,
        ROW,
        ink,
        "\">",
        &icon.unwrap_or_default(),
        r#"<span class="min-w-0 flex-1 truncate [unicode-bidi:plaintext] rtl:text-right">"#,
        &esc(label),
        "</span></button>",
    ]
    .concat()
}

/// `RepostMenu`: repost or take it back, quote, and read the quotes there are.
fn reposts(card: Element, trigger: Element) {
    let id = card.get_attribute("data-post").unwrap_or_default();
    let name = find::<Element>(&card, "[data-slot=author-name]").and_then(|n| n.text_content());
    let post = Post {
        author: String::new(),
        name: name.unwrap_or_default(),
        to: super::post::address_of(&card).unwrap_or_default(),
        id,
        card,
        trigger,
    };
    let t = use_t("feed");
    let again = if post.trigger.has_attribute("data-on") {
        t.s("action-undo-repost", "Undo repost")
    } else {
        t.s("action-repost", "Repost")
    };
    let mut rows = row("repost", Some(Icon::Repeat), again, false);
    rows += &row("quote", Some(Icon::PenSquare), t.s("quote", "Quote"), false);
    // A withheld count may hide some.
    if post.trigger.get_attribute("data-n").is_none_or(|n| n != "0") {
        rows += &row("quotes", Some(Icon::Quote), use_t("f-feed-plus").s("quotes-menu", "View quotes"), false);
    }
    panel(&post, t.s("action-repost", "Repost"), "w-48", &rows);
}

/// Asks the composer to quote the post.
fn quote(post: &Post) {
    let words = find::<Element>(&post.card, ".lq-post__body").and_then(|p| p.text_content()).unwrap_or_default();
    let held = serde_json::json!({ "quote": { "id": post.id, "content": words, "name": post.name } });
    let init = CustomEventInit::new();
    if let Ok(detail) = js_sys::JSON::parse(&held.to_string()) {
        init.set_detail(&detail);
    }
    if let Ok(event) = CustomEvent::new_with_event_init_dict("rmh:compose", &init) {
        let _ = document().dispatch_event(&event);
    }
}

fn holder(post: &Post) -> Option<Element> {
    post.trigger.parent_element()
}

fn open_panel() -> Option<HtmlElement> {
    OPEN.with(|open| open.borrow().as_ref().map(|(_, panel)| panel.clone()))
}

/// A panel by the post's trigger, holding `rows`.
fn panel(post: &Post, label: &str, width: &str, rows: &str) {
    close();
    let html = [
        r#"<div role="menu" aria-label=""#,
        &esc(label),
        r#"" tabindex="-1" data-slot="anchored-menu" data-side="bottom" data-align="end" data-motion="pop" data-state="open" class="anchored-menu surface-overlay py-1.5 "#,
        width,
        r#"" style="top:0;left:0;visibility:hidden">"#,
        rows,
        "</div>",
    ]
    .concat();
    let Some(panel) = dom::append(&html).and_then(|p| p.dyn_into::<HtmlElement>().ok()) else { return };
    // The repost menu opens from its button's start, the post's own from its end.
    let align = if width == "w-48" { Align::Start } else { Align::End };
    let options = menu::Options { side: Side::Bottom, align, over: None, focus: true };
    let held = menu::open(panel.clone(), post.trigger.clone(), options, Rc::new(close));
    set_attr(&post.trigger, "aria-expanded", Some("true"));
    let chosen = post.clone();
    // The listener lives as long as the panel, which is removed on close.
    super::listen(&panel, "click", false, move |event| {
        if let Some(act) = dom::act(&event) {
            event.stop_propagation();
            close();
            choose(&chosen, &act);
        }
    });
    OPEN.with(|open| *open.borrow_mut() = Some((held, panel)));
}

/// The trigger was pressed.
pub fn toggle(trigger: Element) {
    let open = trigger.get_attribute("aria-expanded").as_deref() == Some("true");
    close();
    if open {
        return;
    }
    let Some(card) = trigger.closest(CARD).ok().flatten() else { return };
    if trigger.get_attribute("data-act").as_deref() == Some("repost") {
        return reposts(card, trigger);
    }
    let Some(holder) = trigger.parent_element() else { return };
    let value = |name| holder.get_attribute(name).unwrap_or_default();
    let post = Post {
        id: card.get_attribute("data-post").unwrap_or_default(),
        author: value("data-by"),
        name: value("data-name"),
        to: super::post::address_of(&card).unwrap_or_default(),
        card,
        trigger,
    };
    let t = use_t("feed");
    let me = member();
    let mine = me.as_deref() == Some(post.author.as_str());
    let mut rows = String::new();
    if me.is_some() {
        let saved = holder.has_attribute("data-saved");
        let label = if saved { t.s("bookmark-saved-label", "Saved") } else { t.s("bookmark-label", "Bookmark") };
        rows += &row("bookmark", Some(Icon::Bookmark), label, false);
        if saved {
            rows = rows.replacen("text-site-text-muted", "fill-site-accent text-site-accent", 1);
        }
        rows += &more::art_row("remind", more::ALARM_CLOCK, t.s("remind-me", "Remind me"));
        // A way to the reactions for a keyboard, and one a finger can find. A post on its own page has none.
        if !post.card.has_attribute("data-focal") {
            rows += &row("react", Some(Icon::Smile), t.s("react-label", "React"), false);
        }
        rows += LINE;
    }
    if let Some(label) = super::post_page::translate_label(&post.card) {
        rows += &row("translate", Some(Icon::Languages), label, false);
    }
    rows += &row("share", Some(Icon::Share2), t.s("share", "Share"), false);
    rows += &row("copy", Some(Icon::Link2), t.s("copy-link", "Copy link"), false);
    rows += &more::translate_row(&post);
    if me.is_some() {
        let words = use_t("conversation-controls").s("mute", "Mute this conversation");
        rows += &more::art_row("conv", more::BELL_OFF, words);
    }
    rows += LINE;
    rows += &row("likes", Some(Icon::Heart), t.s("liked-by", "Liked by"), false);
    rows += &row("reposts", Some(Icon::Repeat), t.s("rermharkd-by", "reRMHark'd by"), false);
    let who = me.as_deref().unwrap_or_default();
    let has = |name| holder.has_attribute(name);
    if mine {
        if holder.get_attribute("data-via").is_some_and(|via| via != who) {
            rows += LINE;
            rows += &more::repost_mute_row(&post, who);
        }
        rows += LINE;
        rows += &row("insights", Some(Icon::TrendingUp), t.s("view-insights", "View insights"), false);
        rows += &row("edit", Some(Icon::Pencil), t.s("edit", "Edit"), false);
        let held = edit::stored(&post);
        if !held.pictures.is_empty() {
            let words = use_t("alt-text-editing").s("menu-item", "Edit image descriptions");
            rows += &row("alts", Some(Icon::ImagePlus), words, false);
        } else if !held.gif.is_empty() {
            let words = use_t("gif-descriptions").s("menu-item-gif", "Describe GIF");
            rows += &row("alts", Some(Icon::ImagePlus), words, false);
        }
        if has("data-poll-open") {
            let words = use_t("poll-lifecycle").s("end-poll", "End poll now");
            rows += &row("end-poll", Some(Icon::CircleStop), words, false);
            if has("data-extend") {
                let words = use_t("poll-lifecycle").s("extend-poll", "Extend poll");
                rows += &more::art_row("extend", more::CALENDAR_PLUS, words);
            }
        }
        rows += &more::pin_row(&post);
        rows += LINE;
        rows += &row("delete", Some(Icon::Trash2), t.s("delete", "Delete"), true);
    } else if me.is_some() {
        rows += LINE;
        if !post.author.is_empty() {
            let tip = row("tip", Some(Icon::Coins), t.s("send-tip", "Send tip"), false);
            rows += &tip.replacen("text-site-text-muted", "text-site-warning", 1);
            rows += LINE;
        }
        rows += &row("report", Some(Icon::Flag), t.s("report", "Report"), false);
        rows += &row("mute", Some(Icon::VolumeX), t.s("mute", "Mute"), false);
        rows += &more::repost_mute_row(&post, who);
        rows += &row("block", Some(Icon::Ban), t.s("block", "Block"), true);
    }
    panel(&post, t.s("post-actions", "Post actions"), "w-52", &rows);
    if let (Some(me), Some(open)) = (&me, open_panel()) {
        more::ask(&post, &open, mine, me);
    }
}

/// Takes the post from view. On its own page there is nothing left to show.
fn remove(post: &Post) {
    if window().location().pathname().as_deref() == Ok(post.to.as_str()) {
        go("/");
    } else {
        post.card.remove();
    }
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct Target<'a> {
    target_user_id: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    mute: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    duration: Option<&'a str>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Answer {
    bookmarked: bool,
    blocked: bool,
    already_reported: bool,
}

fn url(post: &Post, rest: &str) -> String {
    ["/api/rmharks/", &post.id, rest].concat()
}

fn choose(post: &Post, act: &str) {
    let t = use_t("feed");
    let link = [&window().location().origin().unwrap_or_default(), post.to.as_str()].concat();
    let post = post.clone();
    if more::choose(&post, act) {
        return;
    }
    match act {
        "copy" => copy(&link),
        "translate" => super::post_page::translate_post(post.card.clone(), post.id.clone()),
        "repost" => super::post::toggle(&post.trigger, post.id.clone(), "/repost", false),
        "react" => reactions(post.card.clone(), None),
        "quote" => quote(&post),
        "quotes" => quotes(&post),
        "share" => share(&post, &link),
        "likes" => engaged(&post, "/like", t.s("liked-by", "Liked by"), t.s("no-likes-yet", "No likes yet")),
        "reposts" => {
            engaged(&post, "/repost", t.s("rermharkd-by", "reRMHark'd by"), t.s("no-rermharks-yet", "No reRMHarks yet"))
        }
        "bookmark" => bookmark(post),
        "edit" => edit::open(post),
        "insights" => owner::insights(&post),
        "moderate" => moderate::open(post),
        "alts" => owner::describe(&post),
        "delete" => spawn_local(async move {
            let t = use_t("feed");
            let ask = Confirm {
                title: t.s("delete-confirm", "Delete this RMHark?").into(),
                danger: true,
                ..Confirm::default()
            };
            // React says nothing when this is refused.
            if confirm(ask).await && api::act::<Answer>("DELETE", &url(&post, "")).await.is_ok() {
                remove(&post);
            }
        }),
        "end-poll" => spawn_local(end_poll(post)),
        "report" => report(&post),
        "mute" => durations(&post),
        "block" => spawn_local(async move {
            let t = use_t("feed");
            let body = Target { target_user_id: &post.author, mute: None, duration: None };
            match api::send::<Answer>("POST", "/api/moderation/block", &body).await {
                Ok(said) if said.blocked => {
                    toast::success(t.s("user-blocked", "User blocked"));
                    remove(&post);
                }
                Ok(_) => {
                    toast::success(t.s("user-unblocked", "User unblocked"));
                }
                Err(error) => refused(&error, t.s("block-error", "Could not block user")),
            }
        }),
        "day" | "week" | "month" | "forever" => mute(post, act),
        _ => {}
    }
}

fn share(post: &Post, link: &str) {
    let name = if post.name.is_empty() { "someone" } else { &post.name };
    let navigator: JsValue = window().navigator().into();
    let Ok(share) = field(&navigator, "share").dyn_into::<js_sys::Function>() else {
        return share::open(post, link);
    };
    let data = js_sys::Object::new();
    let text = ["Check out what ", name, " RMHark'd on RMH Studios!"].concat();
    for (key, value) in [("title", "RMH"), ("text", &text), ("url", link)] {
        let _ = js_sys::Reflect::set(&data, &key.into(), &value.into());
    }
    if let Ok(promise) = share.call1(&navigator, &data)
        && let Ok(promise) = promise.dyn_into::<js_sys::Promise>()
    {
        // Closing the sheet rejects it: nothing went wrong.
        spawn_local(async move {
            let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
        });
    }
}

fn mark_saved(post: &Post, saved: bool) {
    if let Some(holder) = post.trigger.parent_element() {
        set_attr(&holder, "data-saved", saved.then_some(""));
    }
}

fn bookmark(post: Post) {
    let was = post.trigger.parent_element().is_some_and(|holder| holder.has_attribute("data-saved"));
    mark_saved(&post, !was);
    spawn_local(async move {
        let t = use_t("feed");
        match api::act::<Answer>("POST", &url(&post, "/bookmark")).await {
            Ok(said) => {
                mark_saved(&post, said.bookmarked);
                toast::success(if said.bookmarked {
                    t.s("bookmark-saved", "Saved to bookmarks")
                } else {
                    t.s("bookmark-removed", "Removed from bookmarks")
                });
            }
            Err(refused) => {
                mark_saved(&post, was);
                if refused.status == 401 {
                    toast::error(t.s("bookmark-sign-in", "Please sign in to bookmark posts."));
                }
            }
        }
    });
}

/// The card again, as the server draws it now, in its place: a poll's state is the server's markup. The toast and the
/// reader's place in the page stay.
async fn redraw(post: &Post) {
    let location = window().location();
    let path = [location.pathname().unwrap_or_default(), location.search().unwrap_or_default()].concat();
    let card = ["article[data-post='", &post.id, "']"].concat();
    let fresh = dom::served(&path).await.and_then(|page| page.query_selector(&card).ok().flatten());
    match fresh {
        Some(fresh) => {
            let _ = post.card.replace_with_with_node_1(&fresh);
            // What it carries is started again (`post.rs`).
            let init = CustomEventInit::new();
            init.set_bubbles(true);
            if let Ok(event) = CustomEvent::new_with_event_init_dict("rmh:rows", &init) {
                let _ = fresh.dispatch_event(&event);
            }
        }
        // React's page now: only a load shows it.
        None => {
            let _ = location.reload();
        }
    }
}

/// The card redrawn after the menu's own trigger was used: the trigger is a new one, so the reader is handed back to it.
async fn refreshed(post: &Post) {
    redraw(post).await;
    let selector = ["article[data-post='", &post.id, "'] [data-act='menu']"].concat();
    if let Some(trigger) = document().document_element().and_then(|page| find::<Element>(&page, &selector)) {
        dom::focus(&trigger);
    }
}

async fn end_poll(post: Post) {
    let t = use_t("poll-lifecycle");
    let ask = Confirm {
        title: t.s("end-confirm-title", "End this poll now?").into(),
        description: Some(
            t.s(
                "end-confirm-description",
                "It shows its final results and takes no more votes. This cannot be undone.",
            )
            .into(),
        ),
        confirm_label: Some(t.s("end-confirm-action", "End poll").into()),
        danger: true,
        ..Confirm::default()
    };
    if !confirm(ask).await {
        return;
    }
    match api::act::<serde::de::IgnoredAny>("POST", &url(&post, "/poll/end")).await {
        Ok(_) => {
            toast::success(t.s("end-done", "Poll ended"));
            redraw(&post).await;
        }
        Err(error) => refused(&error, t.s("end-error", "Could not end the poll")),
    }
}

/// `MuteDurationChoices`.
fn durations(post: &Post) {
    let t = use_t("timed-mutes");
    let rows = [
        row("day", None, t.s("mute-day", "Mute for 24 hours"), false),
        row("week", None, t.s("mute-week", "Mute for 7 days"), false),
        row("month", None, t.s("mute-month", "Mute for 30 days"), false),
        row("forever", None, t.s("mute-forever", "Mute until I unmute"), false),
    ]
    .concat();
    panel(post, t.s("mute-menu", "Mute this account"), "w-64", &rows);
}

fn mute(post: Post, duration: &str) {
    let duration = duration.to_owned();
    spawn_local(async move {
        let t = use_t("timed-mutes");
        let body = Target { target_user_id: &post.author, mute: Some(true), duration: Some(&duration) };
        match api::send::<Answer>("POST", "/api/moderation/mute", &body).await {
            Ok(_) => {
                toast::success(match duration.as_str() {
                    "day" => t.s("toast-muted-day", "Muted for 24 hours."),
                    "week" => t.s("toast-muted-week", "Muted for 7 days."),
                    "month" => t.s("toast-muted-month", "Muted for 30 days."),
                    _ => t.s("toast-muted-forever", "Muted until you unmute."),
                });
                remove(&post);
            }
            Err(error) => refused(&error, use_t("feed").s("mute-error", "Could not mute user")),
        }
    });
}

#[derive(Deserialize)]
struct Person {
    id: String,
    name: Option<String>,
    username: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

fn person(person: &Person) -> String {
    let filled = |text: &Option<String>| text.clone().filter(|t| !t.is_empty());
    let name = filled(&person.name).or_else(|| filled(&person.username));
    let name = name.unwrap_or_else(|| use_t("feed").s("unknown-user", "Unknown").into());
    let handle = filled(&person.handle);
    let face = match filled(&person.image) {
        Some(src) => crate::avatar::html(Some(&src), &name, 40, ""),
        None => [
            r#"<div class="flex h-10 w-10 shrink-0 items-center justify-center rounded-full bg-site-surface-hover text-sm font-semibold text-site-text">"#,
            &esc(&name.chars().take(1).collect::<String>().to_uppercase()),
            "</div>",
        ]
        .concat(),
    };
    let under = handle.as_deref().map(|handle| {
        [r#"<p class="text-xs text-site-text-muted truncate"><bdi>@"#, &esc(handle), "</bdi></p>"].concat()
    });
    [
        r#"<a class="arrive flex items-center gap-3 px-5 py-3 hover:bg-site-surface-hover active:scale-[0.99] transition-[background-color,scale] duration-site-fast border-b border-site-border/50" href="/u/"#,
        &esc(handle.as_deref().unwrap_or(&person.id)),
        "\">",
        &face,
        r#"<div class="min-w-0"><p class="font-semibold text-site-text text-sm truncate">"#,
        &esc(&name),
        "</p>",
        &under.unwrap_or_default(),
        "</div></a>",
    ]
    .concat()
}

/// `CHAT_REACTION_EMOJIS`.
const REACTIONS: [&str; 6] = ["👍", "❤️", "😂", "😮", "😢", "🔥"];

/// `ReactionMenu`: six to start with and a way to all the rest, at `at` or by the card's menu button.
pub fn reactions(card: Element, at: Option<(i32, i32)>) {
    close();
    let anchor = match at {
        Some((x, y)) => {
            // A point has no element: one of a pixel stands for it (one with no box is given no place).
            let id = "rmh-react-at";
            if let Some(old) = document().get_element_by_id(id) {
                old.remove();
            }
            let (x, y) = (dom::px(x.into()), dom::px(y.into()));
            dom::append(
                &[
                    r#"<div id=""#,
                    id,
                    r#"" style="position:fixed;left:"#,
                    &x,
                    ";top:",
                    &y,
                    r#";width:1px;height:1px"></div>"#,
                ]
                .concat(),
            )
        }
        None => find::<Element>(&card, "[data-act='menu']"),
    };
    let Some(anchor) = anchor else { return };
    let t = use_t("feed");
    const ONE: &str = r#"<button type="button" role="menuitem" class="grid shrink-0 place-items-center rounded-full text-xl leading-none hover:bg-site-surface-hover" style="width:44px;height:44px;corner-shape:round""#;
    let mut html = String::from(
        r#"<div class="flex flex-wrap items-center justify-center gap-0.5 px-1.5" style="max-width:calc(100vw - 16px)">"#,
    );
    for glyph in REACTIONS {
        html += &[ONE, r#" data-react=""#, glyph, r#"">"#, glyph, "</button>"].concat();
    }
    html += &[
        ONE,
        r#" data-more aria-label=""#,
        &esc(t.s("reaction-more", "More emoji")),
        r#"">"#,
        &markup(Icon::Plus, "size-5"),
        "</button></div>",
    ]
    .concat();
    let popover = REACT.with(Popover::clone);
    let spec = Menu {
        role: "menu",
        label: t.s("react-label", "React"),
        class: "",
        side: Side::Top,
        align: Align::Start,
        focus: true,
    };
    let Some(panel) = popover.open(&anchor, &spec, &html) else { return };
    let held = popover.clone();
    let inside = panel.clone();
    popover.listen([
        dom::on(&panel, "click", move |event| {
            let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
            // Not the card's press under it.
            event.stop_propagation();
            if let Some(chosen) = target.closest("[data-react]").ok().flatten() {
                let glyph = chosen.get_attribute("data-react").unwrap_or_default();
                held.close();
                super::post::react_with(&card, &glyph);
            } else if target.closest("[data-more]").ok().flatten().is_some() {
                all_emoji(&anchor, &card);
            }
        }),
        // The arrows go along the row.
        dom::on(&panel, "keydown", move |event| {
            let event = event.unchecked_into::<web_sys::KeyboardEvent>();
            let step = match event.key().as_str() {
                "ArrowRight" => 1,
                "ArrowLeft" => -1,
                _ => return,
            };
            event.prevent_default();
            let buttons = all::<HtmlElement>(&inside, "button");
            let active = document().active_element();
            let at = buttons.iter().position(|button| active.as_ref().is_some_and(|active| **button == *active));
            let next = at.map_or(0, |at| (at as isize + step).rem_euclid(buttons.len() as isize) as usize);
            if let Some(button) = buttons.get(next) {
                let _ = button.focus();
            }
        }),
    ]);
}

/// The whole set, where the six stood.
fn all_emoji(anchor: &Element, card: &Element) {
    let popover = REACT.with(Popover::clone);
    let spec = Menu {
        role: "menu",
        label: use_t("feed").s("reaction-more", "More emoji"),
        class: "p-0",
        side: Side::Top,
        align: Align::Start,
        focus: false,
    };
    let Some(panel) = popover.open(anchor, &spec, r#"<div data-no-twemoji="true"></div>"#) else { return };
    super::emoji_table::warm();
    let Some(host) = panel.first_element_child() else { return };
    let (held, card) = (popover.clone(), card.clone());
    spawn_local(async move {
        let pick: Rc<dyn Fn(String)> = Rc::new(move |glyph| {
            held.close();
            super::post::react_with(&card, &glyph);
        });
        if let Ok(listeners) = super::lazy::emoji(host, pick).await {
            popover.listen(listeners);
        }
    });
}

/// `EditHistoryDialog`: the server draws the versions and what changed between them.
pub fn history(id: String) {
    // `mobileFullscreen` with `max-w-xl`.
    const LOOK: &str = concat!(
        "surface-overlay fixed z-50 grid w-dvw inset-0 left-0 top-0 h-dvh max-h-none max-w-none translate-x-0 translate-y-0 ",
        "content-start gap-5 overflow-y-auto rounded-none p-5 px-4 pb-[max(1rem,env(safe-area-inset-bottom))] ",
        "pt-[max(1rem,env(safe-area-inset-top))] text-site-text rounded-site sm:inset-auto sm:left-1/2 sm:top-1/2 sm:h-auto ",
        "sm:max-h-[85dvh] sm:w-full sm:max-w-xl sm:-translate-x-1/2 sm:-translate-y-1/2 sm:content-normal sm:gap-6 ",
        "sm:rounded-site sm:p-6"
    );
    let body = [
        // Room for the close button, which keeps its corner in a right-to-left page.
        r#"<h2 data-dialog-title class="t-heading" style="padding-right:2.75rem">"#,
        &esc(use_t("feed").s("edit-history-title", "Edit history")),
        r#"</h2><div data-versions><div class="flex justify-center py-8">"#,
        &owner::spinner(),
        "</div></div>",
    ]
    .concat();
    let look = Look { described: false, fullscreen: true, ..Look::new(LOOK) };
    let Some(dialog) = Dialog::open(look, &body, || {}) else { return };
    spawn_local(async move {
        let html = api::part(&["/api/rs/post-history?id=", &id].concat()).await;
        let Some(place) = find::<Element>(dialog.content(), "[data-versions]") else { return };
        match html {
            Ok(html) => {
                place.set_inner_html(&html);
                super::ago::tell();
            }
            Err(_) => {
                let words = use_t("feed").s("edit-history-unavailable", "History unavailable");
                place.set_inner_html(&[r#"<p class="t-body py-8">"#, &esc(words), "</p>"].concat());
            }
        }
    });
}

/// `EngagementListModal`.
fn engaged(post: &Post, path: &'static str, title: &str, none: &'static str) {
    let waiting = r#"<div data-slot="user-row-skeleton" aria-hidden="true" class="flex items-center gap-3 px-5 py-3 border-b border-site-border/50"><div data-slot="skeleton" class="bg-site-bg-subtle size-10 shrink-0 rounded-full"></div><div class="min-w-0 flex-1"><div class="flex h-5 items-center"><div data-slot="skeleton" class="bg-site-bg-subtle rounded-site-sm h-3 w-32 max-w-full"></div></div><div class="flex h-4 items-center"><div data-slot="skeleton" class="bg-site-bg-subtle rounded-site-sm h-2.5 w-20 max-w-full"></div></div></div></div>"#;
    let body = [
        r#"<div class="flex items-center justify-between px-5 py-4 border-b border-site-border shrink-0"><h2 data-dialog-title class="t-heading font-semibold text-lg text-site-text">"#,
        &esc(title),
        r#"</h2></div><div data-list class="overflow-y-auto flex-1"><span class="sr-only" role="status">"#,
        &esc(use_t("common").s("loading", "Loading…")),
        "</span>",
        &waiting.repeat(6),
        "</div>",
    ]
    .concat();
    let look = Look { described: false, ..Look::new(dialog::LIST_MD) };
    let Some(dialog) = Dialog::open(look, &body, || {}) else { return };
    let from = url(post, path);
    spawn_local(async move {
        let people = api::get::<Vec<Person>>(&from).await.unwrap_or_default();
        let Some(list) = find::<Element>(dialog.content(), "[data-list]") else { return };
        if people.is_empty() {
            list.set_inner_html(&[
                r#"<div class="arrive flex flex-col items-center justify-center py-12 px-5 text-center"><p class="text-site-text font-medium mb-1">"#,
                &esc(none),
                "</p></div>",
            ]
            .concat());
        } else {
            list.set_inner_html(&people.iter().map(person).collect::<String>());
        }
    });
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Quoted {
    id: String,
    #[serde(default)]
    content: String,
    created_at: String,
    user: Option<Person>,
}

#[derive(Deserialize)]
struct Thread {
    item: Quoted,
    #[serde(default)]
    quotes: Vec<Quoted>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Quotes {
    items: Vec<Thread>,
    next_cursor: Option<String>,
}

/// `QuotesDialog`: the posts that quote this one, and theirs.
fn quotes(post: &Post) {
    let t = use_t("f-feed-plus");
    let body = [
        r#"<div class="shrink-0 border-b border-site-border px-5 py-4"><h2 data-dialog-title class="text-lg font-semibold text-site-text">"#,
        &esc(t.s("quotes-title", "Quotes")),
        r#"</h2></div><div class="flex-1 overflow-y-auto"><ul data-list class="divide-y divide-site-border/50"></ul><div data-after></div></div>"#,
    ]
    .concat();
    const LOOK: &str = concat!(
        "fixed left-[50%] top-[50%] z-modal w-full max-w-lg translate-x-[-50%] translate-y-[-50%] p-0 gap-0 flex ",
        "flex-col max-h-[80dvh] overflow-hidden surface-overlay"
    );
    let look = Look { described: false, ..Look::new(LOOK) };
    let Some(dialog) = Dialog::open(look, &body, || {}) else { return };
    more_quotes(dialog.content().clone(), url(post, "/quotes"), String::new());
}

fn quoted(post: &Quoted) -> String {
    let user = post.user.as_ref();
    let filled = |text: &Option<String>| text.clone().filter(|t| !t.is_empty());
    let handle = user.and_then(|u| filled(&u.handle));
    let name = user.and_then(|u| filled(&u.name)).or_else(|| handle.clone()).unwrap_or_default();
    let who = handle.clone().or_else(|| user.map(|u| u.id.clone())).unwrap_or_else(|| "_".into());
    let now = Moment::from_ms(js_sys::Date::now() as i64);
    let when = Moment::read(&post.created_at).map(|at| ago(at, now)).unwrap_or_default();
    let under = handle.map(|h| [r#" <bdi class="text-site-text-muted">@"#, &esc(&h), "</bdi>"].concat());
    [
        r#"<a class="flex gap-3 px-5 py-3 transition-colors hover:bg-site-surface-hover" href="/u/"#,
        &esc(&who),
        "/post/",
        &esc(&post.id),
        r#""><div class="min-w-0 flex-1"><p class="truncate text-sm"><span class="font-semibold text-site-text">"#,
        &esc(&name),
        "</span>",
        &under.unwrap_or_default(),
        r#"<span class="text-site-text-muted"> · "#,
        &esc(&when),
        r#"</span></p><p dir="auto" class="mt-0.5 line-clamp-4 whitespace-pre-wrap break-words text-sm text-site-text">"#,
        &esc(&post.content),
        "</p></div></a>",
    ]
    .concat()
}

/// One page of the quotes into the dialog.
fn more_quotes(dialog: Element, from: String, cursor: String) {
    let Some(after) = find::<Element>(&dialog, "[data-after]") else { return };
    let t = use_t("f-feed-plus");
    after.set_inner_html(
        &[
            r#"<p class="py-6 text-center text-sm text-site-text-muted" role="status">"#,
            &esc(use_t("common").s("loading", "Loading…")),
            "</p>",
        ]
        .concat(),
    );
    let path = if cursor.is_empty() {
        from.clone()
    } else {
        [&from, "?cursor=", &String::from(js_sys::encode_uri_component(&cursor))].concat()
    };
    spawn_local(async move {
        let answer = api::get::<Quotes>(&path).await;
        after.set_inner_html("");
        let Some(list) = find::<Element>(&dialog, "[data-list]") else { return };
        let (words, again) = match answer {
            Ok(page) => {
                let rows: String = page
                    .items
                    .iter()
                    .map(|thread| {
                        let inner: String =
                            thread.quotes.iter().map(|q| ["<li>", &quoted(q), "</li>"].concat()).collect();
                        let inner = if inner.is_empty() {
                            inner
                        } else {
                            [r#"<ul class="ml-10 border-l-2 border-site-border">"#, &inner, "</ul>"].concat()
                        };
                        ["<li>", &quoted(&thread.item), &inner, "</li>"].concat()
                    })
                    .collect();
                let _ = list.insert_adjacent_html("beforeend", &rows);
                if list.child_element_count() == 0 {
                    after.set_inner_html(&[
                        r#"<div class="flex flex-col items-center justify-center py-12 px-5 text-center"><p class="text-site-text font-medium mb-1">"#,
                        &esc(t.s("quotes-empty", "No quotes yet")),
                        r#"</p><p class="text-sm text-site-text-muted">"#,
                        &esc(t.s("quotes-empty-hint", "When someone quotes this post, it shows up here.")),
                        "</p></div>",
                    ]
                    .concat());
                }
                match page.next_cursor {
                    Some(next) => (t.s("quotes-more", "Load more quotes"), next),
                    None => return,
                }
            }
            Err(_) => {
                after.set_inner_html(
                    &[
                        r#"<p class="px-5 pt-6 text-center text-sm text-site-text-muted">"#,
                        &esc(t.s("quotes-error", "Could not load quotes.")),
                        "</p>",
                    ]
                    .concat(),
                );
                (t.s("quotes-retry", "Try again"), cursor)
            }
        };
        let button = [
            r#"<div class="flex justify-center px-5 py-4"><button type="button" data-slot="button" class=""#,
            DEFAULT,
            "\">",
            &esc(words),
            "</button></div>",
        ]
        .concat();
        let _ = after.insert_adjacent_html("beforeend", &button);
        if let Some(button) = find::<Element>(&after, "button") {
            // Gone with the button, which the next page replaces.
            super::listen(&button, "click", false, move |_| more_quotes(dialog.clone(), from.clone(), again.clone()));
        }
    });
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct Report<'a> {
    entity_type: &'a str,
    entity_id: &'a str,
    reason: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    details: Option<&'a str>,
}

const CHOICE: &str = "flex cursor-pointer items-center gap-3 rounded-site-sm border px-3 py-2 text-sm transition-colors \
    border-site-border text-site-text-muted hover:bg-site-surface-hover has-checked:border-site-accent \
    has-checked:bg-site-bg-subtle has-checked:text-site-text";

/// The report dialog for what is not a post.
pub fn report_text(entity: &'static str, id: String) {
    report_of(entity, id);
}

fn report(post: &Post) {
    report_of("rmhark", post.id.clone());
}

/// `ReportDialog`, with the site's reasons.
fn report_of(entity: &'static str, id: String) {
    let t = use_t("c-moderation");
    let reasons = [
        ("SPAM", t.s("reason-spam", "Spam or scam")),
        ("HARASSMENT", t.s("reason-harassment", "Harassment or bullying")),
        ("HATE", t.s("reason-hate", "Hate speech")),
        ("VIOLENCE", t.s("reason-violence", "Violence or threats")),
        ("SEXUAL", t.s("reason-sexual", "Sexual or explicit content")),
        ("SELF_HARM", t.s("reason-self-harm", "Self-harm")),
        ("MISINFORMATION", t.s("reason-misinformation", "Misinformation")),
        ("ILLEGAL", t.s("reason-illegal", "Illegal content")),
        ("OTHER", t.s("reason-other", "Something else")),
    ];
    let choices: String = reasons
        .iter()
        .map(|(value, words)| {
            [
                r#"<label class=""#,
                CHOICE,
                r#""><input type="radio" name="report-reason" class="accent-site-accent" value=""#,
                value,
                "\">",
                &esc(words),
                "</label>",
            ]
            .concat()
        })
        .collect();
    let send = html("default", "default", DEFAULT, "send", t.s("submit-report", "Submit report"));
    let body = [
        r#"<div class=""#,
        dialog::HEADER,
        r#""><h2 data-dialog-title class="t-heading">"#,
        &esc(t.s("dialog-title", "Report content")),
        r#"</h2><p data-dialog-description class="text-sm text-site-text-muted">"#,
        &esc(t.s("dialog-description", "Tell us what's wrong. Reports are anonymous to the person you're reporting.")),
        r#"</p></div><fieldset class="space-y-1.5">"#,
        &choices,
        r#"</fieldset><textarea rows="3" maxlength="1000" class="flex w-full rounded-site border border-site-border bg-site-surface text-base sm:text-sm text-site-text placeholder:text-site-text-muted min-h-0 resize-none px-3 py-2" aria-label=""#,
        &esc(t.s("field-report-details", "Report details")),
        r#"" placeholder=""#,
        &esc(t.s("details-placeholder", "Add any details (optional)")),
        r#""></textarea><div class=""#,
        dialog::FOOTER,
        "\">",
        &html("ghost", "default", GHOST, "cancel", t.s("cancel", "Cancel")),
        &send,
        "</div>",
    ]
    .concat();
    let Some(dialog) = Dialog::open(Look::new(dialog::MD), &body, || {}) else { return };
    let Some(send) = find::<Element>(dialog.content(), "[data-act='send']") else { return };
    set_attr(&send, "disabled", Some(""));
    let picked = send.clone();
    dialog.on("change", move |_, _| set_attr(&picked, "disabled", None));
    let open = dialog.clone();
    dialog.on("click", move |content, event| match dom::act(&event).as_deref() {
        Some("cancel") => open.close(),
        Some("send") => {
            let Some(reason) = find::<HtmlInputElement>(content, "input:checked").map(|input| input.value()) else {
                return;
            };
            let details = find::<HtmlTextAreaElement>(content, "textarea").map(|area| area.value()).unwrap_or_default();
            set_attr(&send, "disabled", Some(""));
            let (open, send, id) = (open.clone(), send.clone(), id.clone());
            spawn_local(async move {
                if send_report(entity, &id, &reason, details.trim()).await {
                    open.close();
                } else {
                    set_attr(&send, "disabled", None);
                }
            });
        }
        _ => {}
    });
}

async fn send_report(entity: &'static str, id: &str, reason: &str, details: &str) -> bool {
    let t = use_t("c-moderation");
    let tl = use_t("my-reports");
    let details = (!details.is_empty()).then_some(details);
    let body = Report { entity_type: entity, entity_id: id, reason, details };
    match api::send::<Answer>("POST", "/api/moderation/report", &body).await {
        Ok(sent) => {
            let toast = if sent.already_reported {
                Toast::new(Kind::Info, tl.s("already-reported", "You already have an open report on this."))
            } else {
                Toast::new(Kind::Success, t.s("toast-success", "Thanks — our team will review this."))
            };
            toast.action(tl.s("view-reports", "Your reports"), || go("/settings/security")).show();
            true
        }
        Err(refused) => {
            toast::error(if refused.status == 401 {
                t.s("toast-sign-in", "Please sign in to report content.")
            } else {
                t.s("toast-error", "Could not submit report. Please try again.")
            });
            false
        }
    }
}

/// Who liked or reposted a reply: `at` is `{post}/comment/{reply}`.
pub fn reply_engaged(at: String, trigger: Element, likes: bool) {
    let t = use_t("feed");
    let Some(card) = document().document_element() else { return };
    let post = Post { id: at, author: String::new(), name: String::new(), to: String::new(), card, trigger };
    if likes {
        engaged(&post, "/like", t.s("liked-by", "Liked by"), t.s("no-likes-yet", "No likes yet"));
    } else {
        engaged(&post, "/repost", t.s("rermharkd-by", "reRMHark'd by"), t.s("no-rermharks-yet", "No reRMHarks yet"));
    }
}
