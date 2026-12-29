//! The menu's rows that ask the server something: translation, mutes, pins, reminders, tips and a poll's extension
//! (`RMHarkTranslateControl`, `MuteConversationMenu.tsx`, `RepostMuteMenuItem.tsx`, `PinMenuItems.tsx`,
//! `CommunityPinMenuItems.tsx`, `RemindMeDialog.tsx`, `TipDialog.tsx`, `PollExtendDialog.tsx`).

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use serde_json::json;
use web_sys::{Element, HtmlInputElement, HtmlTextAreaElement};

use super::{Post, api, dom, esc, find, holder, member, panel, row, set_attr, url};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::islands::dialog::{self, Dialog, Look};
use crate::islands::toast::{self, Toast};
use crate::ui::button::{DEFAULT, GHOST, html};

/// The menu's own drawings, as `icons.rs` holds them. That file is all in the main one, which has no room for what
/// only this menu shows.
pub type Art = (&'static str, &'static str);
const SPINNER: Art =
    ("lucide lucide-loader-circle lucide-loader-2", r#"<path d="M21 12a9 9 0 1 1-6.219-8.56"></path>"#);
pub const LOCK_OPEN: Art = (
    "lucide lucide-lock-open lucide-unlock",
    r#"<rect width="18" height="11" x="3" y="11" rx="2" ry="2"></rect><path d="M7 11V7a5 5 0 0 1 9.9-1"></path>"#,
);
const ARROW_UP: Art = ("lucide lucide-arrow-up", r#"<path d="m5 12 7-7 7 7"></path><path d="M12 19V5"></path>"#);
const TIMER: Art = (
    "lucide lucide-timer",
    r#"<line x1="10" x2="14" y1="2" y2="2"></line><line x1="12" x2="15" y1="14" y2="11"></line><circle cx="12" cy="14" r="8"></circle>"#,
);
pub const ALARM_CLOCK: Art = (
    r#"lucide lucide-alarm-clock"#,
    r#"<circle cx="12" cy="13" r="8"></circle><path d="M12 9v4l2 2"></path><path d="M5 3 2 6"></path><path d="m22 6-3-3"></path><path d="M6.38 18.7 4 21"></path><path d="M17.64 18.67 20 21"></path>"#,
);
const ARROW_DOWN: Art =
    (r#"lucide lucide-arrow-down"#, r#"<path d="M12 5v14"></path><path d="m19 12-7 7-7-7"></path>"#);
pub const BELL_OFF: Art = (
    r#"lucide lucide-bell-off"#,
    r#"<path d="M10.268 21a2 2 0 0 0 3.464 0"></path><path d="M17 17H4a1 1 0 0 1-.74-1.673C4.59 13.956 6 12.499 6 8a6 6 0 0 1 .258-1.742"></path><path d="m2 2 20 20"></path><path d="M8.668 3.01A6 6 0 0 1 18 8c0 2.687.77 4.653 1.707 6.05"></path>"#,
);
const CALENDAR_CLOCK: Art = (
    r#"lucide lucide-calendar-clock"#,
    r#"<path d="M16 2v3"></path><path d="M17 15.5v1.7l1 .625"></path><path d="M21 8.936V5a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h3.935"></path><path d="M3 9h9.873"></path><path d="M8 2v3"></path><circle cx="17" cy="17" r="5"></circle>"#,
);
pub const CALENDAR_PLUS: Art = (
    r#"lucide lucide-calendar-plus"#,
    r#"<path d="M16 18h6"></path><path d="M16 2v3"></path><path d="M19 15v6"></path><path d="M21 11.5V5a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h8.3"></path><path d="M3 9h18"></path><path d="M8 2v3"></path>"#,
);
const LANGUAGES: Art = (
    r#"lucide lucide-languages"#,
    r#"<path d="m5 8 6 6"></path><path d="m4 14 6-6 2-3"></path><path d="M2 5h12"></path><path d="M7 2h1"></path><path d="m22 22-5-10-5 10"></path><path d="M14 18h6"></path>"#,
);
const MOON: Art = (
    r#"lucide lucide-moon"#,
    r#"<path d="M20.985 12.486a9 9 0 1 1-9.473-9.472c.405-.022.617.46.402.803a6 6 0 0 0 8.268 8.268c.344-.215.825-.004.803.401"></path>"#,
);
const SUN: Art = (
    r#"lucide lucide-sun"#,
    r#"<circle cx="12" cy="12" r="4"></circle><path d="M12 2v2"></path><path d="M12 20v2"></path><path d="m4.93 4.93 1.41 1.41"></path><path d="m17.66 17.66 1.41 1.41"></path><path d="M2 12h2"></path><path d="M20 12h2"></path><path d="m6.34 17.66-1.41 1.41"></path><path d="m19.07 4.93-1.41 1.41"></path>"#,
);

/// `icons::markup` for one of them.
pub fn art((name, body): Art, class: &str) -> String {
    markup(Icon::Coins, class)
        .replacen("lucide lucide-coins", name, 1)
        .split_once('>')
        .map_or_else(String::new, |(open, _)| [open, ">", body, "</svg>"].concat())
}

/// A row drawn with one of them.
pub fn art_row(act: &str, drawing: Art, label: &str) -> String {
    let drawn = art(drawing, "h-4 w-4 shrink-0 text-site-text-muted");
    row(act, None, label, false).replacen(r#"<span class="min-w-0"#, &[&drawn, r#"<span class="min-w-0"#].concat(), 1)
}

/// The sentence `useRefusalText().maybe` gives: the server's words, translated where they are the taxonomy's own.
pub fn refusal(refused: &api::ApiError) -> Option<String> {
    let said = refused.message.as_deref().filter(|said| !said.is_empty())?;
    let t = use_t("errors");
    let words = match said {
        "Sign in to continue" => t.s("unauthorized", "Sign in to continue"),
        "You don't have access to this" => t.s("forbidden", "You don't have access to this"),
        "Check the form and try again" => t.s("invalidInput", "Check the form and try again"),
        "That doesn't exist (or was removed)" => t.s("notFound", "That doesn't exist (or was removed)"),
        "Someone else changed this first" => t.s("conflict", "Someone else changed this first"),
        "Slow down for a moment" => t.s("rateLimited", "Slow down for a moment"),
        "You don't have enough coins" => t.s("insufficientCoins", "You don't have enough coins"),
        "Something went wrong on our side" => t.s("internal", "Something went wrong on our side"),
        _ => said,
    };
    Some(words.to_owned())
}

/// A toast of the refusal, or of `fallback` when the server gave none.
pub fn refused(error: &api::ApiError, fallback: &str) {
    toast::error(refusal(error).unwrap_or_else(|| fallback.to_owned()));
}

fn pinned_row(act: &str, icon: Icon, words: &str, on: bool) -> String {
    let drawn = row(act, Some(icon), words, false);
    if on { drawn.replacen("text-site-text-muted", "fill-site-accent text-site-accent", 1) } else { drawn }
}

pub fn translate_row(post: &Post) -> String {
    let t = use_t("feed");
    let Some(holder) = holder(post) else { return String::new() };
    if !holder.has_attribute("data-words") {
        return String::new();
    }
    let shown = find::<Element>(&post.card, "[data-translation]");
    let busy = holder.has_attribute("data-translating");
    let words = if busy {
        t.s("translating", "Translating…")
    } else {
        match &shown {
            Some(text) if !text.has_attribute("hidden") => t.s("show-original", "Show original"),
            Some(_) => t.s("show-translation", "Show translation"),
            None => t.s("translate", "Translate"),
        }
    };
    let drawn = art_row("translate", LANGUAGES, words);
    if busy {
        drawn.replacen(r#"type="button""#, r#"type="button" disabled="" aria-disabled="true""#, 1)
    } else {
        drawn
    }
}

/// The rows whose words depend on an answer: drawn with what the card says, then put right.
pub fn ask(post: &Post, panel: &Element, mine: bool, me: &str) {
    let has = |name| holder(post).is_some_and(|holder| holder.has_attribute(name));
    let (from, open) = (url(post, "/mute"), panel.clone());
    spawn_local(async move {
        #[derive(Deserialize)]
        struct State {
            mode: String,
        }
        let Ok(state) = api::get::<State>(&from).await else { return };
        if state.mode != "all" {
            let words = use_t("conversation-controls").s("unmute-conversation", "Unmute conversation");
            swap(&open, "conv", &row("conv-unmute", Some(Icon::Bell), words, false));
        }
    });
    if let Some((id, name)) = repost_target(post, me) {
        let open = panel.clone();
        spawn_local(async move {
            #[derive(Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct State {
                #[serde(default)]
                target_off: bool,
            }
            let from = ["/api/feed/repost-mutes?target=", &id].concat();
            if api::get::<State>(&from).await.is_ok_and(|state| state.target_off) {
                swap(&open, "repost-off", &repost_row(&name, true));
            }
        });
    }
    if mine {
        let (from, open, pinned) = (url(post, "/pin"), panel.clone(), has("data-pinned"));
        spawn_local(async move {
            if let Ok(state) = api::get::<Pins>(&from).await {
                swap(&open, "pin", &pin_rows(Some(&state), pinned));
            }
        });
    }
    // "Moderate" comes before the community's rows, so both wait in one task.
    let (open, id, slug) = (panel.clone(), post.id.clone(), community(post));
    spawn_local(async move {
        if !mine && admin().await && open.is_connected() {
            let words = use_t("feed").s("moderate-post", "Moderate");
            let drawn = row("moderate", Some(Icon::ShieldAlert), words, true);
            let _ = open.insert_adjacent_html("beforeend", &[super::LINE, &drawn].concat());
        }
        let Some(slug) = slug else { return };
        let Ok(pins) = api::get::<CommunityPins>(&["/api/communities/", &slug, "/pins"].concat()).await else {
            return;
        };
        if pins.can_moderate && open.is_connected() {
            let _ = open.insert_adjacent_html("beforeend", &community_rows(&pins.order, &id));
        }
    });
}

/// Whether the reader is a site admin, asked of the session once a page.
async fn admin() -> bool {
    thread_local!(static KNOWN: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) });
    if let Some(known) = KNOWN.get() {
        return known;
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct User {
        #[serde(default)]
        is_admin: bool,
    }
    #[derive(Deserialize)]
    struct Session {
        user: User,
    }
    let Ok(session) = api::get::<Session>("/api/auth/get-session").await else { return false };
    KNOWN.set(Some(session.user.is_admin));
    session.user.is_admin
}

fn swap(panel: &Element, act: &str, with: &str) {
    if let Some(old) = find::<Element>(panel, &["[data-act='", act, "']"].concat()) {
        let held = document().active_element().is_some_and(|active| active == old);
        let before = old.previous_element_sibling();
        old.set_outer_html(with);
        if held {
            let new = match before {
                Some(before) => before.next_element_sibling(),
                None => panel.first_element_child(),
            };
            if let Some(new) = new {
                dom::focus(&new);
            }
        }
    }
}

/// Whose reposts a member can turn off from this post (`repostMuteTarget`).
fn repost_target(post: &Post, me: &str) -> Option<(String, String)> {
    let holder = holder(post)?;
    let (id, name) = match holder.get_attribute("data-via") {
        Some(id) => (id, holder.get_attribute("data-via-name").unwrap_or_default()),
        None => (post.author.clone(), post.name.clone()),
    };
    (!id.is_empty() && id != me).then_some((id, name))
}

fn repost_words(name: &str, off: bool) -> String {
    let t = use_t("repost-mutes");
    let name = if name.is_empty() { t.s("someone", "this member") } else { name };
    if off {
        t.with("turn-on", "Turn on reposts from {{name}}", &[("name", &name)]).into_owned()
    } else {
        t.with("turn-off", "Turn off reposts from {{name}}", &[("name", &name)]).into_owned()
    }
}

fn repost_row(name: &str, off: bool) -> String {
    row(if off { "repost-on" } else { "repost-off" }, Some(Icon::Repeat2), &repost_words(name, off), false)
}

pub fn repost_mute_row(post: &Post, me: &str) -> String {
    repost_target(post, me).map(|(_, name)| repost_row(&name, false)).unwrap_or_default()
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct RepostMute<'a> {
    target_user_id: &'a str,
    off: bool,
}

async fn set_reposts(id: &str, off: bool) -> Result<(), api::ApiError> {
    let body = RepostMute { target_user_id: id, off };
    api::send::<serde::de::IgnoredAny>("POST", "/api/feed/repost-mutes", &body).await.map(|_| ())
}

fn repost_mute(post: &Post, off: bool) {
    let Some((id, name)) = repost_target(post, &member().unwrap_or_default()) else { return };
    spawn_local(async move {
        let t = use_t("repost-mutes");
        let name = if name.is_empty() { t.s("someone", "this member").to_owned() } else { name };
        if let Err(error) = set_reposts(&id, off).await {
            return refused(&error, t.s("error", "Could not change reposts for this member"));
        }
        if !off {
            toast::success(t.with("turned-on", "Reposts from {{name}} are back on", &[("name", &name)]).into_owned());
            return;
        }
        let gone = ["article[data-feed-post] [data-via='", &id, "']"].concat();
        let hidden: Vec<Element> = document()
            .document_element()
            .map(|page| dom::all::<Element>(&page, &gone))
            .unwrap_or_default()
            .iter()
            .filter_map(|holder| holder.closest(super::CARD).ok().flatten())
            .collect();
        for card in &hidden {
            set_attr(card, "hidden", Some(""));
        }
        let words = t.with("turned-off", "Reposts from {{name}} are off", &[("name", &name)]).into_owned();
        Toast::new(toast::Kind::Success, words)
            .action(t.s("undo", "Undo"), move || {
                let (id, hidden) = (id.clone(), hidden.clone());
                spawn_local(async move {
                    match set_reposts(&id, false).await {
                        Ok(()) => hidden.iter().for_each(|card| set_attr(card, "hidden", None)),
                        Err(error) => refused(&error, use_t("repost-mutes").s("undo-error", "Could not undo that")),
                    }
                });
            })
            .show();
    });
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Pins {
    pinned: bool,
    pinned_order: Option<u32>,
    pinned_count: u32,
    limit: u32,
}

/// Until the answer arrives the row follows what the post already says.
fn pin_rows(state: Option<&Pins>, said: bool) -> String {
    let t = use_t("profile-pins");
    let pinned = state.map_or(said, |state| state.pinned);
    let words = if pinned {
        t.s("unpin", "Unpin from profile").to_owned()
    } else if let Some(state) = state.filter(|state| state.pinned_count < state.limit) {
        let (at, max) = (state.pinned_count + 1, state.limit);
        t.with("pin-slot", "Pin to profile ({{position}} of {{max}})", &[("position", &at), ("max", &max)]).into_owned()
    } else {
        t.s("pin", "Pin to profile").to_owned()
    };
    let mut rows = pinned_row("pin", Icon::Pin, &words, pinned);
    let Some((order, count)) = state.and_then(|s| Some((s.pinned_order?, s.pinned_count))).filter(|_| pinned) else {
        return rows;
    };
    let numbers: &[(&str, &dyn std::fmt::Display)] = &[("position", &order), ("total", &count)];
    let mut push = |act, drawing: Art, words, label: std::borrow::Cow<'_, str>| {
        let named = [r#"type="button" aria-label=""#, &esc(&label), "\""].concat();
        rows += &art_row(act, drawing, words).replacen(r#"type="button""#, &named, 1);
    };
    if order > 1 {
        let label = t.with("move-up-label", "Move up, pinned {{position}} of {{total}}", numbers);
        push("pin-up", ARROW_UP, t.s("move-up", "Move up"), label);
    }
    if order < count {
        let label = t.with("move-down-label", "Move down, pinned {{position}} of {{total}}", numbers);
        push("pin-down", ARROW_DOWN, t.s("move-down", "Move down"), label);
    }
    rows
}

pub fn pin_row(post: &Post) -> String {
    pin_rows(None, holder(post).is_some_and(|holder| holder.has_attribute("data-pinned")))
}

/// The card's "Pinned" line follows the pin.
fn mark_pinned(post: &Post, pinned: bool) {
    if let Some(holder) = holder(post) {
        set_attr(&holder, "data-pinned", pinned.then_some(""));
    }
    let line = find::<Element>(&post.card, ":scope > [data-pinned-line]");
    match line {
        Some(line) if !pinned => line.remove(),
        None if pinned => {
            let words = esc(use_t("profile-pins").s("pinned-label", "Pinned"));
            let line = [
                r#"<p data-pinned-line class="t-meta mb-2 inline-flex items-center gap-1">"#,
                &markup(Icon::Pin, "h-3 w-3"),
                &words,
                "</p>",
            ]
            .concat();
            if let Some(anatomy) = find::<Element>(&post.card, ":scope > [data-slot='post-anatomy']") {
                let _ = anatomy.insert_adjacent_html("beforebegin", &line);
            }
        }
        _ => {}
    }
}

fn pin(post: Post, direction: Option<&'static str>) {
    spawn_local(async move {
        let t = use_t("profile-pins");
        let answer = match direction {
            None => api::act::<Pins>("POST", &url(&post, "/pin")).await,
            Some(direction) => {
                api::send::<Pins>("POST", &url(&post, "/pin/move"), &json!({ "direction": direction })).await
            }
        };
        match answer {
            Ok(next) => {
                mark_pinned(&post, next.pinned);
                toast::success(match direction {
                    Some("up") => t.s("moved-up", "Moved up"),
                    Some(_) => t.s("moved-down", "Moved down"),
                    None if next.pinned => t.s("pinned", "Pinned to your profile"),
                    None => t.s("unpinned", "Unpinned from your profile"),
                });
            }
            // The refusal for a fourth pin is the server's 409.
            Err(error) if direction.is_none() && error.status == 409 => {
                let max = 3;
                let words = t.count(
                    "limit-reached",
                    "You can pin up to {{max}} post. Unpin one first.",
                    "You can pin up to {{max}} posts. Unpin one first.",
                    max,
                );
                toast::error(words.replace("{{max}}", "3"));
            }
            Err(error) => refused(
                &error,
                match direction {
                    None => t.s("pin-error", "Could not change the pin"),
                    Some(_) => t.s("move-error", "Could not move the pin"),
                },
            ),
        }
    });
}

fn community(post: &Post) -> Option<String> {
    // Only a top-level post of the community can be pinned: a repost wraps another.
    if post.card.get_attribute("data-feed-post") != post.card.get_attribute("data-post") {
        return None;
    }
    holder(post)?.get_attribute("data-community")
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct CommunityPins {
    order: Vec<String>,
    can_moderate: bool,
}

fn community_rows(order: &[String], id: &str) -> String {
    let t = use_t("community-pins");
    let at = order.iter().position(|post| post == id);
    let mut rows = super::LINE.to_owned();
    let Some(at) = at else {
        return rows + &row("cpin", Some(Icon::Pin), t.s("pin", "Pin to community"), false);
    };
    rows += &row("cunpin", Some(Icon::PinOff), t.s("unpin", "Unpin from community"), false);
    if at > 0 {
        rows += &row("cpin-up", Some(Icon::ArrowUp), t.s("move-up", "Move up"), false);
    }
    if at + 1 < order.len() {
        rows += &art_row("cpin-down", ARROW_DOWN, t.s("move-down", "Move down"));
    }
    rows
}

fn community_pin(post: Post, act: String) {
    let Some(slug) = community(&post) else { return };
    spawn_local(async move {
        let t = use_t("community-pins");
        let pins = ["/api/communities/", &slug, "/pins"].concat();
        type Any = serde::de::IgnoredAny;
        let (answer, done, failed) = match act.as_str() {
            "cpin" => (
                api::send::<Any>("POST", &pins, &json!({ "postId": post.id })).await,
                t.s("pinned", "Post pinned"),
                t.s("pin-error", "Could not pin the post"),
            ),
            "cunpin" => (
                api::act::<Any>("DELETE", &[&pins, "/", &post.id].concat()).await,
                t.s("unpinned", "Post unpinned"),
                t.s("unpin-error", "Could not unpin the post"),
            ),
            _ => {
                let failed = t.s("move-error", "Could not move the pin");
                let mut order = match api::get::<CommunityPins>(&pins).await {
                    Ok(found) => found.order,
                    Err(error) => return refused(&error, failed),
                };
                let Some(at) = order.iter().position(|id| *id == post.id) else { return };
                let to = if act == "cpin-up" { at.checked_sub(1) } else { Some(at + 1) };
                let Some(to) = to.filter(|to| *to < order.len()) else { return };
                order.swap(at, to);
                let answer = api::send::<Any>("PUT", &pins, &json!({ "postIds": order })).await;
                (answer, t.s("moved", "Pinned posts reordered"), failed)
            }
        };
        match answer {
            Ok(_) => {
                toast::success(done);
            }
            // The one 409 of a pin is the limit; React reads its `code`.
            Err(error) if error.status == 409 && act == "cpin" => {
                toast::error(t.s("limit-reached", "A community can pin three posts. Unpin one first."));
            }
            Err(error) => refused(&error, failed),
        }
    });
}

fn conversation_choices(post: &Post) {
    let t = use_t("conversation-controls");
    let rows = [
        row("conv-mentions", None, t.s("mute-mentions", "Mentions only"), false),
        row("conv-24h", None, t.s("mute-24h", "Mute for 24 hours"), false),
        row("conv-7d", None, t.s("mute-7d", "Mute for 7 days"), false),
        row("conv-forever", None, t.s("mute-forever", "Mute until I turn it back on"), false),
    ]
    .concat();
    panel(post, t.s("mute-menu", "Mute this conversation"), "w-64", &rows);
}

fn mute_conversation(post: Post, choice: Option<String>) {
    spawn_local(async move {
        let t = use_t("conversation-controls");
        type Any = serde::de::IgnoredAny;
        let path = url(&post, "/mute");
        match choice {
            Some(choice) => match api::send::<Any>("PUT", &path, &json!({ "choice": choice })).await {
                Ok(_) => {
                    toast::success(if choice == "mentions" {
                        t.s("toast-mentions-only", "You will only hear about replies to you and mentions.")
                    } else {
                        t.s("toast-muted", "Conversation muted.")
                    });
                }
                Err(_) => {
                    toast::error(t.s("error-mute", "Could not mute this conversation."));
                }
            },
            None => match api::act::<Any>("DELETE", &path).await {
                Ok(_) => {
                    toast::success(t.s("toast-unmuted", "Conversation unmuted."));
                }
                Err(_) => {
                    toast::error(t.s("error-unmute", "Could not unmute this conversation."));
                }
            },
        }
    });
}

fn translate(post: Post) {
    if let Some(text) = find::<Element>(&post.card, "[data-translation]") {
        let show = text.has_attribute("hidden");
        set_attr(&text, "hidden", (!show).then_some(""));
        return;
    }
    let Some(holder) = holder(&post) else { return };
    set_attr(&holder, "data-translating", Some(""));
    spawn_local(async move {
        #[derive(Deserialize)]
        struct Answer {
            #[serde(default)]
            text: String,
        }
        // `LOCALE_TO_LANGUAGE_NAME`.
        let lang = document().document_element().and_then(|page| page.get_attribute("lang")).unwrap_or_default();
        let language = match lang.as_str() {
            "zh" => "Chinese",
            "ar" => "Arabic",
            "es" => "Spanish",
            "fr" => "French",
            "hi" => "Hindi",
            "ja" => "Japanese",
            "pt" => "Portuguese",
            "ru" => "Russian",
            _ => "English",
        };
        let from = [&url(&post, "/translate"), "?to=", language].concat();
        match api::get::<Answer>(&from).await {
            Ok(answer) if !answer.text.is_empty() => {
                if let Some(words) = find::<Element>(&post.card, "[data-slot='post-main'] .t-post") {
                    let drawn = [
                        r#"<p data-translation class="arrive t-body mt-2 border-s-2 border-site-border ps-3 break-words whitespace-pre-wrap">"#,
                        &esc(&answer.text),
                        "</p>",
                    ]
                    .concat();
                    // Under the post's words and poll, above its thread link and media, where React puts it.
                    let below = words.parent_element().and_then(|all| {
                        find::<Element>(&all, ":scope > a[href*='/thread/'], :scope > [data-slot='post-media']")
                    });
                    let _ = match below {
                        Some(below) => below.insert_adjacent_html("beforebegin", &drawn),
                        None => {
                            words.parent_element().map_or(Ok(()), |all| all.insert_adjacent_html("beforeend", &drawn))
                        }
                    };
                }
            }
            Ok(_) => {}
            Err(_) => {
                toast::error(use_t("feed").s("translate-error", "Could not translate this post."));
            }
        }
        set_attr(&holder, "data-translating", None);
    });
}

pub fn heading(title: &str, under: Option<&str>, cut: &str) -> String {
    let under = under.map(|under| {
        [r#"<p data-dialog-description class="text-sm text-site-text-muted"#, cut, "\">", &esc(under), "</p>"].concat()
    });
    [
        r#"<div class=""#,
        dialog::HEADER,
        r#""><h2 data-dialog-title class="t-heading">"#,
        &esc(title),
        "</h2>",
        &under.unwrap_or_default(),
        "</div>",
    ]
    .concat()
}

/// `resolvePreset`, in the reader's own clock.
fn preset(id: &str) -> js_sys::Date {
    let now = js_sys::Date::now();
    let hour = || js_sys::Date::new(&(now + 3_600_000.0).into());
    let at = js_sys::Date::new_0();
    match id {
        "tonight" => {
            at.set_hours(20);
        }
        "tomorrow" => {
            at.set_date(at.get_date() + 1);
            at.set_hours(9);
        }
        "week" => {
            at.set_date(at.get_date() + 7);
            at.set_hours(9);
        }
        _ => return hour(),
    }
    at.set_minutes(0);
    at.set_seconds(0);
    at.set_milliseconds(0);
    if id == "tonight" && at.get_time() <= now + 900_000.0 { hour() } else { at }
}

fn when(at: &js_sys::Date) -> String {
    let options = js_sys::Object::new();
    for (key, value) in [("weekday", "short"), ("hour", "numeric"), ("minute", "2-digit")] {
        let _ = js_sys::Reflect::set(&options, &key.into(), &value.into());
    }
    let lang = document().document_element().and_then(|page| page.get_attribute("lang")).unwrap_or_default();
    at.to_locale_string(&lang, &options).into()
}

/// For `<input type="datetime-local">`.
fn local_input(at: &js_sys::Date) -> String {
    let pad = |n: u32| if n < 10 { ["0", &n.to_string()].concat() } else { n.to_string() };
    [
        &at.get_full_year().to_string(),
        "-",
        &pad(at.get_month() + 1),
        "-",
        &pad(at.get_date()),
        "T",
        &pad(at.get_hours()),
        ":",
        &pad(at.get_minutes()),
    ]
    .concat()
}

fn remind(post: &Post) {
    let t = use_t("c-saves");
    let name = if post.name.is_empty() { "someone" } else { &post.name };
    let label = use_t("feed").with("remind-post-label", "Post by {{name}}", &[("name", &name)]).into_owned();
    let mut rows = String::new();
    for (id, icon, words) in [
        ("hour", TIMER, t.s("remind-hour", "In 1 hour")),
        ("tonight", MOON, t.s("remind-tonight", "Tonight")),
        ("tomorrow", SUN, t.s("remind-tomorrow", "Tomorrow morning")),
        ("week", CALENDAR_CLOCK, t.s("remind-week", "Next week")),
    ] {
        let hint = [
            r#"<span class="shrink-0 text-xs tabular-nums text-site-text-muted">"#,
            &esc(&when(&preset(id))),
            "</span>",
        ]
        .concat();
        // A list in a dialog, not a dropdown panel that clips its rows: each row keeps its own shape.
        rows += &art_row(id, icon, words)
            .replacen("min-h-9", "min-h-11", 1)
            .replacen("rounded-none", "rounded-none rounded-site-sm", 1)
            .replacen("</button>", &[&hint, "</button>"].concat(), 1);
    }
    let clock = art(ALARM_CLOCK, "h-5 w-5 text-site-accent");
    let title = heading(t.s("remind-title", "Remind me"), Some(&label), " truncate").replacen(
        r#"class="t-heading">"#,
        &[r#"class="t-heading flex items-center gap-2">"#, &clock].concat(),
        1,
    );
    let set = [
        r#"<button data-slot="button" data-variant="default" data-size="default" class=""#,
        DEFAULT,
        r#"" type="submit" data-act="set"><span data-slot="button-content" class="inline-grid min-w-0 items-center justify-items-center gap-[inherit]"><span class="col-start-1 row-start-1 inline-flex items-center justify-center gap-[inherit]">"#,
        &esc(t.s("remind-save", "Set")),
        r#"</span><span aria-hidden="true" class="col-start-1 row-start-1 inline-flex items-center justify-center gap-[inherit] invisible">"#,
        &art(SPINNER, ""),
        "</span></span></button>",
    ]
    .concat();
    let body = [
        &title,
        r#"<div class="-mx-3 flex flex-col gap-1" role="menu" aria-label=""#,
        &esc(t.s("remind-presets", "Quick times")),
        "\">",
        &rows,
        r#"</div><form class="flex items-end gap-3 border-t border-site-border pt-5"><label class="flex min-w-0 flex-1 flex-col gap-2 text-xs text-site-text-muted">"#,
        &esc(t.s("remind-pick", "Pick a time")),
        r#"<input data-slot="input" type="datetime-local" class=""#,
        super::edit::FIELD,
        r#" h-10 min-w-0 px-3" value=""#,
        &local_input(&preset("tomorrow")),
        r#"" min=""#,
        &local_input(&js_sys::Date::new_0()),
        r#""></label>"#,
        &set,
        "</form>",
    ]
    .concat();
    let Some(dialog) = Dialog::open(Look::new(dialog::SM_REMIND), &body, || {}) else { return };
    let (open, id, to) = (dialog.clone(), post.id.clone(), post.to.clone());
    dialog.on("submit", |_, event| event.prevent_default());
    dialog.on("click", move |content, event| {
        if content.has_attribute("data-saving") {
            return;
        }
        let at = match dom::act(&event).as_deref() {
            Some("set") => {
                event.prevent_default();
                let Some(input) = find::<HtmlInputElement>(content, "input") else { return };
                let at = js_sys::Date::new(&input.value().into());
                if at.get_time().is_nan() {
                    return;
                }
                at
            }
            Some(choice) => preset(choice),
            None => return,
        };
        let (open, id, to, label) = (open.clone(), id.clone(), to.clone(), label.clone());
        saving(content, true);
        spawn_local(async move {
            let t = use_t("c-saves");
            let body = json!({
                "kind": "post", "targetId": id, "label": label, "url": to,
                "remindAt": String::from(at.to_iso_string()),
            });
            match api::send::<serde::de::IgnoredAny>("POST", "/api/reminders", &body).await {
                Ok(_) => {
                    let when = when(&at);
                    toast::success(t.with("remind-set", "Reminder set for {{when}}", &[("when", &when)]).into_owned());
                    open.close();
                }
                Err(error) => {
                    saving(open.content(), false);
                    refused(&error, t.s("remind-error", "Couldn't set the reminder"));
                }
            }
        });
    });
}

/// The quick times and "Set" wait while one is being saved.
fn saving(content: &Element, on: bool) {
    let flag = on.then_some("");
    set_attr(content, "data-saving", flag);
    for button in dom::all::<Element>(content, "[role='menu'] button, [data-act='set']") {
        set_attr(&button, "disabled", flag);
    }
    let Some(set) = find::<Element>(content, "[data-act='set']") else { return };
    set_attr(&set, "data-loading", flag);
    set_attr(&set, "aria-busy", on.then_some("true"));
    for (at, cell) in dom::all::<Element>(&set, "[data-slot='button-content'] > span").iter().enumerate() {
        let _ = cell.class_list().toggle_with_force("invisible", (at == 0) == on);
    }
    if let Some(spinner) = find::<Element>(&set, "[data-slot='button-content'] svg") {
        let _ = spinner.class_list().toggle_with_force("animate-spin", on);
    }
}

const AMOUNT: &str = "rounded-site-sm border px-1 py-2 text-sm font-semibold transition-colors ";
/// `lib/economy/tip.schema.ts`.
const TIP_MIN: u32 = 1;
const TIP_MAX: u32 = 100_000;
const TIP_NOTE_MAX: &str = "280";
/// `components/ui/CoinIcon.tsx`.
pub fn coin(class: &str) -> String {
    [
        r##"<svg class=""##,
        class,
        r##"" viewBox="0 0 16 16" fill="none" xmlns="http://www.w3.org/2000/svg"><circle cx="8" cy="8" r="7" fill="#F5A623" stroke="#D4920B" stroke-width="1"></circle><text x="8" y="11.5" text-anchor="middle" fill="#8B6914" font-size="9" font-weight="bold" font-family="sans-serif">R</text></svg>"##,
    ]
    .concat()
}

fn tip(post: &Post) {
    let t = use_t("c-economy");
    let coin_drawn = coin("inline h-3.5 w-3.5");
    let amounts: String = [5, 10, 25, 50, 100]
        .iter()
        .map(|amount| {
            let amount = amount.to_string();
            [r#"<button type="button" data-act=""#, &amount, "\">", &coin_drawn, " ", &amount, "</button>"].concat()
        })
        .collect();
    let max = TIP_MAX.to_string();
    let lang = document().document_element().and_then(|page| page.get_attribute("lang")).unwrap_or_default();
    let shown_max = String::from(js_sys::Number::from(TIP_MAX).to_locale_string(&lang));
    let to =
        (!post.name.is_empty()).then(|| t.with("tip-dialog-to", "To {{name}}", &[("name", &post.name)]).into_owned());
    let body = [
        &heading(t.s("tip-dialog-title", "Send a tip"), to.as_deref(), ""),
        r#"<div class="grid grid-cols-5 gap-2" role="group" aria-label=""#,
        &esc(t.s("tip-amount-group-label", "Tip amount")),
        "\">",
        &amounts,
        r#"</div><label class="block text-xs text-site-text-muted">"#,
        &esc(t.s("custom-amount", "Custom amount")),
        r#"<input data-slot="input" type="number" min="1" max=""#,
        &max,
        r#"" value="10" class=""#,
        super::edit::FIELD,
        r#" h-auto mt-1 px-3 py-2"><span class="mt-1 block text-site-text-muted">"#,
        &esc(&t.with("tip-max-hint", "Maximum per tip: {{max}}", &[("max", &shown_max)])),
        r#"</span></label><textarea data-slot="textarea" dir="auto" rows="2" maxlength=""#,
        TIP_NOTE_MAX,
        r#"" class=""#,
        super::edit::FIELD,
        r#" leading-relaxed min-h-0 resize-none px-3 py-2" aria-label=""#,
        &esc(t.s("field-tip-note", "Tip note")),
        r#"" placeholder=""#,
        &esc(t.s("note-placeholder", "Add a note (optional)")),
        r#""></textarea><div class=""#,
        dialog::FOOTER,
        "\">",
        &html("ghost", "default", GHOST, "cancel", t.s("cancel", "Cancel")),
        &html("default", "default", DEFAULT, "send", ""),
        "</div>",
    ]
    .concat();
    let Some(dialog) = Dialog::open(Look::new(dialog::SM_WIDE), &body, || {}) else { return };
    draw_tip(dialog.content());
    dialog.on("input", |content, _| draw_tip(content));
    let (open, to, id) = (dialog.clone(), post.author.clone(), post.id.clone());
    let name = post.name.clone();
    dialog.on("click", move |content, event| {
        let Some(input) = find::<HtmlInputElement>(content, "input") else { return };
        match dom::act(&event).as_deref() {
            Some("cancel") => open.close(),
            Some("send") => {
                let Ok(amount) = input.value().parse::<u32>() else { return };
                let t = use_t("c-economy");
                if !(TIP_MIN..=TIP_MAX).contains(&amount) {
                    toast::error(t.s("tip-invalid", "That tip amount isn't allowed."));
                    return;
                }
                let note =
                    find::<HtmlTextAreaElement>(content, "textarea").map(|area| area.value()).unwrap_or_default();
                let note = note.trim();
                let mut body = json!({ "recipientId": to, "amount": amount, "entityType": "rmhark", "entityId": id });
                if !note.is_empty() {
                    body["note"] = note.into();
                }
                let Some(send) = find::<Element>(content, "[data-act='send']") else { return };
                if send.has_attribute("disabled") {
                    return;
                }
                tipping(content, true);
                send.set_text_content(Some(t.s("sending", "Sending…")));
                let (open, name) = (open.clone(), name.clone());
                spawn_local(async move {
                    match api::send::<serde::de::IgnoredAny>("POST", "/api/coins/tip", &body).await {
                        Ok(_) => {
                            let recipient = if name.is_empty() { name } else { [" to ", &name].concat() };
                            let words = t.count(
                                "tip-success",
                                "Tipped {{amount}} coin{{recipient}}!",
                                "Tipped {{amount}} coins{{recipient}}!",
                                amount as usize,
                            );
                            let words = words.replace("{{amount}}", &amount.to_string());
                            toast::success(words.replace("{{recipient}}", &recipient));
                            open.close();
                        }
                        Err(error) => {
                            if error.status == 401 {
                                toast::error(t.s("tip-sign-in", "Please sign in to tip."));
                            } else {
                                refused(&error, t.s("tip-error", "Could not send tip"));
                            }
                            tipping(open.content(), false);
                            draw_tip(open.content());
                        }
                    }
                });
            }
            Some(amount) => {
                input.set_value(amount);
                draw_tip(content);
            }
            None => {}
        }
    });
}

/// Not dismissable mid-send: closing would hide whether the coins moved.
fn tipping(content: &Element, on: bool) {
    set_attr(content, "data-busy", on.then_some(""));
    for button in dom::all::<Element>(content, "[data-act='send'], [data-act='cancel'], [data-slot='dialog-close']") {
        set_attr(&button, "disabled", on.then_some(""));
    }
}

/// Marks the chosen amount and writes it on the button.
fn draw_tip(content: &Element) {
    let value = find::<HtmlInputElement>(content, "input").map(|input| input.value()).unwrap_or_default();
    for button in dom::all::<Element>(content, "[role='group'] button") {
        let on = button.get_attribute("data-act").as_deref() == Some(value.as_str());
        let look = if on {
            "border-site-accent bg-site-bg-subtle text-site-text"
        } else {
            "border-site-border text-site-text-muted hover:bg-site-surface-hover"
        };
        set_attr(&button, "class", Some(&[AMOUNT, look].concat()));
        set_attr(&button, "aria-pressed", Some(if on { "true" } else { "false" }));
    }
    let Some(send) = find::<Element>(content, "[data-act='send']") else { return };
    let amount = value.parse::<u32>().unwrap_or(0);
    set_attr(&send, "disabled", (amount < TIP_MIN).then_some(""));
    let words = [
        r#"<span class="inline-flex items-center gap-1">"#,
        &esc(use_t("c-economy").s("tip-btn", "Tip")),
        " ",
        &coin("h-4 w-4"),
        " ",
        &amount.to_string(),
        "</span>",
    ]
    .concat();
    send.set_inner_html(&words);
}

fn extend(post: &Post) {
    let t = use_t("poll-lifecycle");
    let allowed = holder(post).and_then(|holder| holder.get_attribute("data-extend")).unwrap_or_default();
    let allowed: Vec<&str> = allowed.split(',').collect();
    let mut choices = String::new();
    for (days, words) in [
        ("1", t.s("extend-1-day", "Extend by 1 day")),
        ("3", t.s("extend-3-days", "Extend by 3 days")),
        ("7", t.s("extend-7-days", "Extend by 7 days")),
    ] {
        let button = html("default", "default", DEFAULT, days, words);
        choices +=
            &if allowed.contains(&days) { button } else { button.replacen("<button", r#"<button disabled="""#, 1) };
    }
    let limit = (["1", "3", "7"].iter().any(|days| !allowed.contains(days))).then(|| {
        let words = t.s("extend-limit-hint", "A poll can run for 30 days from its post at most.");
        [r#"<p class="t-meta">"#, &esc(words), "</p>"].concat()
    });
    let body = [
        &heading(t.s("extend-title", "Extend poll"), None, ""),
        r#"<div class="flex flex-col gap-2">"#,
        &choices,
        "</div>",
        &limit.unwrap_or_default(),
        r#"<div class=""#,
        dialog::FOOTER,
        "\">",
        &html("ghost", "default", GHOST, "cancel", t.s("extend-cancel", "Cancel")),
        "</div>",
    ]
    .concat();
    let look = Look { described: false, ..Look::new(dialog::SM_WIDE) };
    let Some(dialog) = Dialog::open(look, &body, || {}) else { return };
    let (open, path) = (dialog.clone(), url(post, "/poll/extend"));
    let post = post.clone();
    let mut busy = false;
    dialog.on("click", move |_, event| {
        let Some(act) = dom::act(&event) else { return };
        let Ok(days) = act.parse::<u32>() else { return open.close() };
        if std::mem::replace(&mut busy, true) {
            return;
        }
        let (open, path, post) = (open.clone(), path.clone(), post.clone());
        spawn_local(async move {
            let t = use_t("poll-lifecycle");
            match api::send::<serde::de::IgnoredAny>("POST", &path, &json!({ "days": days })).await {
                Ok(_) => {
                    open.close();
                    toast::success(t.s("extend-done", "Poll extended"));
                    super::redraw(&post).await;
                }
                Err(error) => {
                    refused(&error, t.s("extend-error", "Could not extend the poll"));
                    open.close();
                }
            }
        });
    });
}

/// The rows of this file that were pressed; false when `act` is none of them.
pub fn choose(post: &Post, act: &str) -> bool {
    let post = post.clone();
    match act {
        "translate" => translate(post),
        "remind" => remind(&post),
        "tip" => tip(&post),
        "extend" => extend(&post),
        "conv" => conversation_choices(&post),
        "conv-unmute" => mute_conversation(post, None),
        "repost-off" => repost_mute(&post, true),
        "repost-on" => repost_mute(&post, false),
        "pin" => pin(post, None),
        "pin-up" => pin(post, Some("up")),
        "pin-down" => pin(post, Some("down")),
        "cpin" | "cunpin" | "cpin-up" | "cpin-down" => community_pin(post, act.to_owned()),
        _ => match act.strip_prefix("conv-") {
            Some(choice) => mute_conversation(post, Some(choice.to_owned())),
            None => return false,
        },
    }
    true
}
