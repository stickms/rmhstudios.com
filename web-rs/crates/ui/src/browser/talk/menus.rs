//! What opens over the conversation: a message's acts, the conversation's, the pickers, saved replies, send later,
//! and the two lines the pane asks for by itself (their away message, what is scheduled).

use std::rc::Rc;

use leptos::task::spawn_local;
use serde_json::{Value, json};
use wasm_bindgen::JsValue;
use web_sys::{Element, HtmlInputElement};

use super::{Held, compose, find, refresh, rich, row_of, set_attr, side, slash, target, text_of};
use crate::address::segment;
use crate::browser::compose::popover::{Menu, Popover};
use crate::browser::dom::{self, esc, on};
use crate::browser::lazy::Sheet;
use crate::browser::{api, document, lazy, window};
use crate::calc::placement::{Align, Side};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::islands::dialogs::Confirm;
use crate::islands::toast;

/// `CHAT_REACTION_EMOJIS`.
const REACTIONS: [&str; 6] = ["👍", "❤️", "😂", "😮", "😢", "🔥"];
/// `MESSAGE_EDIT_WINDOW_MS`.
const EDIT_MS: f64 = 900_000.0;

fn item(act: &str, icon: Icon, label: &str) -> String {
    [
        "<button type=\"button\" role=\"menuitem\" class=\"talk-item\" data-act=\"",
        act,
        "\">",
        &markup(icon, "size-4"),
        "<span>",
        &esc(label),
        "</span></button>",
    ]
    .concat()
}

fn link(href: &str, icon: Icon, label: &str) -> String {
    [
        "<a role=\"menuitem\" class=\"talk-item\" href=\"",
        &esc(href),
        "\">",
        &markup(icon, "size-4"),
        "<span>",
        &esc(label),
        "</span></a>",
    ]
    .concat()
}

/// A menu by `anchor` whose presses `run` hears, by their `data-act`.
fn open(
    talk: &Held,
    anchor: &Element,
    role: &str,
    label: &str,
    side: Side,
    html: &str,
    run: impl Fn(&str, &Element) + 'static,
) -> Option<Element> {
    let spec = Menu { role, label, class: "talk-menu", side, align: Align::End, focus: role == "menu" };
    let panel = talk.menu.open(anchor, &spec, html)?;
    let menu = talk.menu.clone();
    let press = on(&panel, "click", move |event| {
        let Some(at) = target(&event) else { return };
        if let Ok(Some(button)) = at.closest("[data-act]") {
            let act = button.get_attribute("data-act").unwrap_or_default();
            if act != "stay" {
                run(&act, &button);
                if !button.has_attribute("data-keep") {
                    menu.close();
                }
            }
        } else if at.closest("a").ok().flatten().is_some() {
            menu.close();
        }
    });
    talk.menu.listen([press]);
    Some(panel)
}

pub fn react(talk: &Held, id: String, emoji: String) {
    let path = talk.path("/react");
    let (talk, next) = (talk.clone(), rich::after(talk, &id));
    spawn_local(async move {
        let _ = api::send::<Value>("POST", &path, &json!({ "messageId": id, "emoji": emoji })).await;
        rich::changed(talk, id, next).await;
    });
}

pub fn message(talk: &Held, anchor: &Element, row: &Element) {
    let Some(id) = row.get_attribute("data-id") else { return };
    let group = talk.group();
    let mine = row.class_list().contains("talk-msg--mine");
    let gone = row.has_attribute("data-gone");
    let text = text_of(row);
    let said = !gone && !text.trim().is_empty();
    let age =
        js_sys::Date::now() - js_sys::Date::new(&row.get_attribute("data-at").unwrap_or_default().into()).get_time();
    let mut html = String::new();
    if !gone {
        html += "<div class=\"talk-quick\" role=\"group\">";
        for emoji in REACTIONS {
            html += &[
                "<button type=\"button\" class=\"talk-icon\" data-act=\"quick\" data-emoji=\"",
                emoji,
                "\">",
                emoji,
                "</button>",
            ]
            .concat();
        }
        html += &[
            "<button type=\"button\" class=\"talk-icon\" data-act=\"any\" data-keep aria-label=\"",
            &esc(&talk.word("more-emoji")),
            "\">",
            &markup(Icon::Plus, "size-4"),
            "</button></div>",
        ]
        .concat();
    }
    // A group's messages are not edited, quoted, hidden or unsent.
    if group && !gone {
        html += &item("thread", Icon::MessageSquareText, &talk.word("thread"));
    }
    if !group && mine && said && age < EDIT_MS && !row.has_attribute("data-voice") {
        html += &item("edit", Icon::Pencil, &talk.word("edit"));
    }
    if said {
        if !group {
            html += &item("reply", Icon::Reply, &talk.word("reply"));
        }
        html += &item("copy", Icon::Copy, &talk.word("copy"));
    }
    let forwards = row.get_attribute("data-forward").and_then(|n| n.parse::<u32>().ok());
    if forwards.is_some() {
        html += &item("forward", Icon::Forward, use_t("f-messaging").s("forward-message", "Forward"));
    }
    // A day after sending, the descriptions of one's own pictures can still be changed.
    if mine && !gone && age < 86_400_000.0 && row.query_selector(".talk-shots img").ok().flatten().is_some() {
        let said = use_t("alt-text-editing").s("menu-item", "Edit image descriptions");
        html += &item("alts", Icon::Image, said);
    }
    if said {
        html += &item("keep", Icon::Save, use_t("saved-replies").s("save-as-reply", "Save as reply"));
    }
    let pinned = row.has_attribute("data-pinned");
    if !gone {
        let (icon, word) = if pinned { (Icon::PinOff, "unpin-message") } else { (Icon::Pin, "pin-message") };
        html += &item("pin-message", icon, &talk.word(word));
    }
    if !mine && !gone {
        html += &item("report", Icon::Flag, &talk.word("report"));
    }
    if !group {
        html += &item("hide", Icon::EyeOff, &talk.word("hide"));
    }
    if !group && mine && !gone {
        html += &item("unsend", Icon::Undo2, &talk.word("unsend"));
    }
    let (held, anchor_again, row) = (talk.clone(), anchor.clone(), row.clone());
    let label = talk.word("react");
    open(talk, anchor, "menu", &label, Side::Top, &html, move |act, button| match act {
        "quick" => react(&held, id.clone(), button.get_attribute("data-emoji").unwrap_or_default()),
        "any" => any_emoji(&held, &anchor_again, id.clone()),
        "thread" => {
            let (held, id) = (held.clone(), id.clone());
            set_timeout_soon(move || sheet(&held, Sheet::Thread { message: id }));
        }
        "edit" => {
            let (held, id) = (held.clone(), id.clone());
            // After the menu has given the focus back.
            set_timeout_soon(move || compose::edit(&held, id));
        }
        "reply" => {
            let (held, text) = (held.clone(), text.clone());
            set_timeout_soon(move || compose::quote(&held, &text));
        }
        "copy" => {
            let _ = window().navigator().clipboard().write_text(&text);
        }
        "alts" => {
            let pictures = dom::all::<Element>(&row, ".talk-shots img")
                .iter()
                .map(|img| {
                    let get = |name| img.get_attribute(name).unwrap_or_default();
                    (get("src"), get("data-alt"))
                })
                .collect();
            let (held, id) = (held.clone(), id.clone());
            set_timeout_soon(move || sheet(&held, Sheet::Alts { message: id, pictures }));
        }
        "forward" => {
            // Passed on too often, and it goes to one chat at a time (`FORWARD_MANY_THRESHOLD`).
            let many = forwards.is_some_and(|n| n > 5);
            let (held, id) = (held.clone(), id.clone());
            set_timeout_soon(move || sheet(&held, Sheet::Forward { message: id, many }));
        }
        "keep" => {
            let (held, text) = (held.clone(), text.clone());
            set_timeout_soon(move || sheet(&held, Sheet::Replies(Some(text))));
        }
        "report" => {
            let id = id.clone();
            spawn_local(async move {
                let _ = lazy::report("dm", id).await;
            });
        }
        "hide" => hide(&held, id.clone(), true, None),
        "pin-message" => rich::pin(&held, id.clone(), !pinned),
        "unsend" => unsend(&held, id.clone()),
        _ => {}
    });
}

fn set_timeout_soon(run: impl FnOnce() + 'static) {
    leptos::prelude::set_timeout(run, std::time::Duration::from_millis(30));
}

fn any_emoji(talk: &Held, anchor: &Element, id: String) {
    let held = talk.clone();
    picker(
        talk,
        anchor,
        Rc::new(move |emoji: String| {
            held.menu.close();
            react(&held, id.clone(), emoji);
        }),
    );
}

fn hide(talk: &Held, id: String, hidden: bool, next: Option<String>) {
    let path = talk.path("/hide");
    let next = next.or_else(|| rich::after(talk, &id));
    if hidden && let Some(row) = row_of(talk, &id) {
        row.remove();
    }
    let talk = talk.clone();
    spawn_local(async move {
        let body = json!({ "messageId": id, "hidden": hidden });
        let done = api::send::<Value>("POST", &path, &body).await.is_ok();
        rich::changed(talk.clone(), id.clone(), next.clone()).await;
        if !done {
            toast::error(talk.word("hide-failed"));
        } else if hidden {
            let (held, undo) = (talk.clone(), talk.word("undo"));
            toast::Toast::new(toast::Kind::Success, talk.word("hidden"))
                .action(undo, move || hide(&held, id.clone(), false, next.clone()))
                .show();
        }
    });
}

pub(super) async fn agreed(title: String, about: String, label: String) -> bool {
    let question =
        Confirm { title, description: Some(about), confirm_label: Some(label), danger: true, ..Confirm::default() };
    match lazy::confirm(question).await {
        Ok(answer) => answer.await,
        Err(_) => false,
    }
}

fn unsend(talk: &Held, id: String) {
    let (talk, next) = (talk.clone(), rich::after(talk, &id));
    spawn_local(async move {
        if !agreed(talk.word("unsend-title"), talk.word("unsend-about"), talk.word("unsend-do")).await {
            return;
        }
        match api::send::<Value>("POST", &talk.path("/unsend"), &json!({ "messageId": id })).await {
            Ok(_) => rich::changed(talk, id, next).await,
            Err(error) => {
                toast::error(error.message.unwrap_or_else(|| talk.word("unsend-failed")));
            }
        }
    });
}

fn preference(talk: &Held, anchor: &Element, body: Value, mark: &'static str, value: Option<String>) {
    let mut body = body;
    body["scopeKey"] = json!(["dm:", &talk.id()].concat());
    let (talk, anchor) = (talk.clone(), anchor.clone());
    spawn_local(async move {
        match api::send::<Value>("PUT", "/api/preferences/conversation", &body).await {
            Ok(_) => {
                set_attr(&anchor, mark, value.as_deref());
                super::muted_line(&talk);
                side(talk).await;
            }
            Err(error) => {
                toast::error(error.message.unwrap_or_else(|| talk.word("went-wrong")));
            }
        }
    });
}

pub fn conversation(talk: &Held, anchor: &Element) {
    let profile = anchor.get_attribute("data-profile").unwrap_or_default();
    let other = anchor.get_attribute("data-other").unwrap_or_default();
    let pinned = anchor.has_attribute("data-pinned");
    let muted = anchor
        .get_attribute("data-muted")
        .is_some_and(|until| js_sys::Date::new(&until.into()).get_time() > js_sys::Date::now());
    let mut html = link(&profile, Icon::User, &talk.word("profile"));
    html +=
        &item("pin", if pinned { Icon::PinOff } else { Icon::Pin }, &talk.word(if pinned { "unpin" } else { "pin" }));
    if muted {
        html += &item("unmute", Icon::Bell, &talk.word("unmute"));
    } else {
        html += &item("mute-day", Icon::BellOff, &talk.word("mute-day"));
        html += &item("mute-week", Icon::BellOff, &talk.word("mute-week"));
    }
    html += &item("block", Icon::Ban, &talk.word("block"));
    html += &item("options", Icon::SlidersHorizontal, use_t("f-messaging").s("options-title", "Chat options"));
    // Calls run where the hub does.
    if !other.is_empty() && document().body().is_some_and(|b| b.has_attribute("data-hub")) {
        html += &item("group", Icon::UsersRound, &talk.word("group-call"));
    }
    let (held, button) = (talk.clone(), anchor.clone());
    let label = anchor.get_attribute("aria-label").unwrap_or_default();
    open(talk, anchor, "menu", &label, Side::Bottom, &html, move |act, _| {
        let later = |days: f64| {
            let at = js_sys::Date::new(&JsValue::from_f64(js_sys::Date::now() + days * 86_400_000.0));
            String::from(at.to_iso_string())
        };
        match act {
            "pin" => {
                preference(&held, &button, json!({ "pinned": !pinned }), "data-pinned", (!pinned).then(String::new))
            }
            "unmute" => preference(&held, &button, json!({ "muteUntil": null }), "data-muted", None),
            "mute-day" | "mute-week" => {
                let until = later(if act == "mute-day" { 1.0 } else { 7.0 });
                preference(&held, &button, json!({ "muteUntil": until }), "data-muted", Some(until.clone()));
            }
            "block" => block(&held),
            "group" => {
                let other = other.clone();
                spawn_local(async move {
                    let _ = lazy::group_call(other).await;
                });
            }
            "options" => {
                let held = held.clone();
                set_timeout_soon(move || sheet(&held, Sheet::Options));
            }
            _ => {}
        }
    });
}

fn block(talk: &Held) {
    let talk = talk.clone();
    spawn_local(async move {
        if !agreed(talk.word("block-title"), talk.word("block-about"), talk.word("block")).await {
            return;
        }
        let body = json!({ "targetUserId": talk.pane("data-other") });
        match api::send::<Value>("POST", "/api/moderation/block", &body).await {
            Ok(said) if said["blocked"] == true => {
                toast::success(talk.word("blocked"));
                let _ = window().location().assign("/messages");
            }
            // The endpoint turns the block over: a second press must not undo the first.
            Ok(_) => {
                let _ = api::send::<Value>("POST", "/api/moderation/block", &body).await;
                let _ = window().location().assign("/messages");
            }
            Err(error) => {
                toast::error(error.message.unwrap_or_else(|| talk.word("went-wrong")));
            }
        }
    });
}

fn picker_menu(talk: &Held, anchor: &Element) -> Option<Element> {
    let spec = Menu {
        role: "dialog",
        label: &talk.word("more-emoji"),
        class: "p-0",
        side: Side::Top,
        align: Align::Start,
        focus: false,
    };
    talk.menu.open(anchor, &spec, "<div></div>")
}

/// The emoji picker, fetched when first asked for.
fn picker(talk: &Held, anchor: &Element, pick: Rc<dyn Fn(String)>) {
    let Some(panel) = picker_menu(talk, anchor) else { return };
    let Some(host) = panel.first_element_child() else { return };
    let menu: Popover = talk.menu.clone();
    spawn_local(async move {
        let _ = lazy::talk_emoji(menu, host, pick).await;
    });
}

pub fn emoji(talk: &Held, anchor: &Element) {
    let held = talk.clone();
    picker(talk, anchor, Rc::new(move |emoji: String| compose::insert(&held, &emoji)));
}

pub fn gif(talk: &Held, anchor: &Element, query: String) {
    let (menu, anchor, held) = (talk.menu.clone(), anchor.clone(), talk.clone());
    spawn_local(async move {
        let chosen = Box::new(move |url: String, alt: String| {
            held.state.borrow_mut().gif = Some((url, alt));
            compose::pending(&held);
            if let Some(field) = held.field() {
                let _ = field.focus();
            }
        });
        if lazy::talk_gif(menu, anchor, chosen).await.is_ok() && !query.is_empty() {
            slash::search(&query);
        }
    });
}

/// Opens one of the conversation's dialogs, fetched when first asked for.
pub fn sheet(talk: &Held, which: Sheet) {
    talk.menu.close();
    let held = talk.clone();
    // A change to an old message is not in the latest rows.
    let old = match &which {
        Sheet::Alts { message, .. } => Some((message.clone(), rich::after(talk, message))),
        _ => None,
    };
    let done: Rc<dyn Fn()> = Rc::new(move || {
        scheduled(&held);
        if let Some((id, next)) = old.clone() {
            spawn_local(rich::changed(held.clone(), id, next));
        }
        let held = held.clone();
        spawn_local(async move {
            refresh(held.clone()).await;
            side(held).await;
        });
    });
    let chat = talk.chat();
    spawn_local(async move {
        let _ = lazy::talk_sheets(which, chat, done).await;
    });
}

/// What can be made here besides words: a poll, a list, a throw of the dice.
pub fn add(talk: &Held, anchor: &Element) {
    let t = use_t("f-messaging");
    let n = use_t("notifications-inbox");
    let narrow = window().inner_width().ok().and_then(|w| w.as_f64()).unwrap_or_default() < 480.0;
    let mut html = String::new();
    // The narrow row has no room for the GIF button.
    if narrow {
        html += &item("gif", Icon::Gif, use_t("feed").s("menu-add-gif", "Add GIF"));
    }
    html += &item("poll", Icon::BarChart3, n.s("talk-new-poll", "New poll"));
    html += &item("checklist", Icon::ListChecks, t.s("checklist-new", "New checklist"));
    html += &item("roll", Icon::Dices, n.s("talk-roll", "Roll a die"));
    html += &item("flip", Icon::Coins, t.s("cmd-flip", "Flip a coin"));
    let (held, button) = (talk.clone(), anchor.clone());
    let label = anchor.get_attribute("aria-label").unwrap_or_default();
    open(talk, anchor, "menu", &label, Side::Top, &html, move |act, _| match act {
        "gif" => {
            let (held, button) = (held.clone(), button.clone());
            set_timeout_soon(move || gif(&held, &button, String::new()));
        }
        "poll" | "checklist" => {
            let which = if act == "poll" { Sheet::Poll } else { Sheet::Checklist };
            let held = held.clone();
            set_timeout_soon(move || sheet(&held, which));
        }
        "roll" => slash::post(&held, "/roll".into(), false),
        "flip" => slash::post(&held, "/flip".into(), false),
        _ => {}
    });
}

pub fn edit_scheduled(talk: &Held, button: &Element) {
    let get = |name| button.get_attribute(name).unwrap_or_default();
    sheet(talk, Sheet::Scheduled { id: get("data-id"), content: get("data-content"), at: get("data-at") });
}

pub fn saved(talk: &Held, anchor: &Element) {
    let (talk, anchor) = (talk.clone(), anchor.clone());
    spawn_local(async move {
        let Ok(answer) = api::get::<Value>("/api/saved-replies").await else {
            toast::error(talk.word("went-wrong"));
            return;
        };
        let replies = answer["replies"].as_array().cloned().unwrap_or_default();
        let mut html: String = replies
            .iter()
            .enumerate()
            .map(|(i, r)| {
                [
                    "<button type=\"button\" role=\"menuitem\" class=\"talk-item\" data-act=\"use\" data-at=\"",
                    &i.to_string(),
                    "\"><span dir=\"auto\">",
                    &esc(r["title"]
                        .as_str()
                        .filter(|t| !t.is_empty())
                        .or_else(|| r["body"].as_str())
                        .unwrap_or_default()),
                    "</span></button>",
                ]
                .concat()
            })
            .collect();
        if html.is_empty() {
            html = ["<p class=\"talk-item\">", &esc(&talk.word("no-replies")), "</p>"].concat();
        }
        html += &item("manage", Icon::Pencil, use_t("saved-replies").s("manage", "Manage saved replies"));
        let held = talk.clone();
        let label = anchor.get_attribute("aria-label").unwrap_or_default();
        open(&talk, &anchor, "menu", &label, Side::Top, &html, move |act, button| {
            if act == "manage" {
                let held = held.clone();
                set_timeout_soon(move || sheet(&held, Sheet::Replies(None)));
            }
            if act != "use" {
                return;
            }
            let at = button.get_attribute("data-at").and_then(|a| a.parse::<usize>().ok());
            let Some(reply) = at.and_then(|i| replies.get(i)) else { return };
            let text = reply["body"].as_str().unwrap_or_default().replace("{{name}}", &held.pane("data-name"));
            let id = reply["id"].as_str().unwrap_or_default().to_owned();
            let held = held.clone();
            set_timeout_soon(move || compose::insert(&held, &text));
            spawn_local(async move {
                let path = ["/api/saved-replies/", &segment(&id), "/use"].concat();
                let _ = api::act::<Value>("POST", &path).await;
            });
        });
    });
}

/// Nine in the morning of a day `ahead` of today, in the reader's clock.
fn morning(ahead: u32) -> js_sys::Date {
    let at = js_sys::Date::new_0();
    at.set_date(at.get_date() + ahead);
    at.set_hours(9);
    at.set_minutes(0);
    at.set_seconds(0);
    at
}

pub fn later(talk: &Held, anchor: &Element) {
    let day = js_sys::Date::new_0().get_day();
    let monday = if day == 0 { 1 } else { 8 - day };
    let html = [
        item("tomorrow", Icon::CalendarClock, &talk.word("tomorrow")),
        item("monday", Icon::CalendarClock, &talk.word("monday")),
        [
            "<label class=\"talk-item talk-item--field\" data-act=\"stay\"><span>",
            &esc(&talk.word("when")),
            "</span><input type=\"datetime-local\" class=\"surface-field\"></label>",
        ]
        .concat(),
        item("at", Icon::Send, &talk.word("schedule")),
    ]
    .concat();
    let held = talk.clone();
    let label = anchor.get_attribute("aria-label").unwrap_or_default();
    open(talk, anchor, "dialog", &label, Side::Top, &html, move |act, button| {
        let at = match act {
            "tomorrow" => morning(1),
            "monday" => morning(monday),
            _ => {
                let typed = button
                    .parent_element()
                    .and_then(|panel| find::<HtmlInputElement>(&panel, "input"))
                    .map(|i| i.value())
                    .unwrap_or_default();
                js_sys::Date::new(&typed.into())
            }
        };
        if at.get_time().is_finite() {
            schedule(&held, String::from(at.to_iso_string()));
        }
    });
}

fn schedule(talk: &Held, at: String) {
    let text = talk.field().map(|f| f.value().trim().to_owned()).unwrap_or_default();
    let (images, gif) = {
        let state = talk.state.borrow();
        (state.images.clone(), state.gif.clone())
    };
    if text.is_empty() && images.is_empty() && gif.is_none() {
        return;
    }
    let mut body = json!({ "chatId": talk.id(), "content": text, "sendAt": at });
    if let Some((url, alt)) = gif {
        body["gifUrl"] = json!(url);
        if !alt.trim().is_empty() {
            body["gifAlt"] = json!(alt.trim());
        }
    }
    if !images.is_empty() {
        body["imageUrls"] = json!(images.iter().map(|i| &i.0).collect::<Vec<_>>());
        body["imageAlts"] = json!(images.iter().map(|i| &i.1).collect::<Vec<_>>());
    }
    let talk = talk.clone();
    spawn_local(async move {
        match api::send::<Value>("POST", "/api/messages/scheduled", &body).await {
            Ok(_) => {
                {
                    let mut state = talk.state.borrow_mut();
                    state.images.clear();
                    state.gif = None;
                }
                compose::pending(&talk);
                compose::fill(&talk, "");
                scheduled(&talk);
            }
            Err(error) => {
                toast::error(error.message.unwrap_or_else(|| talk.word("went-wrong")));
            }
        }
    });
}

/// What waits to be sent here, under the thread.
pub fn scheduled(talk: &Held) {
    let talk = talk.clone();
    let turn = talk.turn.get();
    spawn_local(async move {
        let path = ["/api/messages/scheduled?chatId=", &segment(&talk.id())].concat();
        let Ok(answer) = api::get::<Value>(&path).await else { return };
        let Some(holder) = talk.within(".talk-scheduled") else { return };
        if talk.turn.get() != turn {
            return;
        }
        let rows = answer["messages"].as_array().cloned().unwrap_or_default();
        let locale = crate::browser::page_locale().code;
        let button = |act: &str, id: &str, icon: Icon, label: String| {
            [
                "<button type=\"button\" class=\"talk-icon\" data-act=\"",
                act,
                "\" data-id=\"",
                &esc(id),
                "\" aria-label=\"",
                &esc(&label),
                "\" title=\"",
                &esc(&label),
                "\">",
                &markup(icon, "size-4"),
                "</button>",
            ]
            .concat()
        };
        let html: String = rows
            .iter()
            .map(|row| {
                let id = row["id"].as_str().unwrap_or_default();
                let at = js_sys::Date::new(&row["sendAt"].as_str().unwrap_or_default().into());
                let when = String::from(at.to_locale_string(locale, &JsValue::UNDEFINED));
                let failed = if row["status"] == "failed" { talk.word("failed") } else { talk.word("scheduled") };
                [
                    "<li><span><strong>",
                    &esc(&failed),
                    "</strong> ",
                    &esc(&when),
                    "<br><bdi>",
                    &esc(row["content"].as_str().unwrap_or_default()),
                    "</bdi></span>",
                    &[
                        "<button type=\"button\" class=\"talk-icon\" data-act=\"schedule-edit\" data-id=\"",
                        &esc(id),
                        "\" data-content=\"",
                        &esc(row["content"].as_str().unwrap_or_default()),
                        "\" data-at=\"",
                        &esc(row["sendAt"].as_str().unwrap_or_default()),
                        "\" aria-label=\"",
                        &esc(use_t("send-later").s("edit", "Edit")),
                        "\">",
                        &markup(Icon::Pencil, "size-4"),
                        "</button>",
                    ]
                    .concat(),
                    &button("send-now", id, Icon::Send, talk.word("send-now")),
                    &button("unschedule", id, Icon::Trash2, talk.word("cancel")),
                    "</li>",
                ]
                .concat()
            })
            .collect();
        set_attr(&holder, "hidden", html.is_empty().then_some(""));
        holder.set_inner_html(&["<ul>", &html, "</ul>"].concat());
    });
}

pub fn scheduled_act(talk: &Held, act: &str, button: &Element) {
    let id = segment(&button.get_attribute("data-id").unwrap_or_default());
    let now = act == "send-now";
    let path = ["/api/messages/scheduled/", &id, if now { "/send-now" } else { "" }].concat();
    let talk = talk.clone();
    spawn_local(async move {
        if let Err(error) = api::act::<Value>(if now { "POST" } else { "DELETE" }, &path).await {
            toast::error(error.message.unwrap_or_else(|| talk.word("went-wrong")));
        }
        scheduled(&talk);
        refresh(talk).await;
    });
}

/// Their away message, under their name.
pub fn away(talk: &Held) {
    let other = talk.pane("data-other");
    if other == talk.pane("data-viewer") {
        return;
    }
    let talk = talk.clone();
    let turn = talk.turn.get();
    spawn_local(async move {
        let path = ["/api/messages/away/", &segment(&other), "/status"].concat();
        let Ok(said) = api::get::<Value>(&path).await else { return };
        if talk.turn.get() != turn || said["active"] != true {
            return;
        }
        let Some(state) = talk.within(".talk-state") else { return };
        let (Some(ends), Some(zone)) = (said["endsAt"].as_str(), said["tz"].as_str()) else { return };
        // The last day they are away is the one before the moment it ends, where they are.
        let at = js_sys::Date::new(&(js_sys::Date::new(&ends.into()).get_time() - 1.0).into());
        let options = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&options, &"month".into(), &"short".into());
        let _ = js_sys::Reflect::set(&options, &"day".into(), &"numeric".into());
        let _ = js_sys::Reflect::set(&options, &"timeZone".into(), &zone.into());
        let day = String::from(at.to_locale_date_string(crate::browser::page_locale().code, &options));
        let line =
            dom::build(&["<span class=\"talk-away\">", &markup(Icon::Moon, "size-4"), "<span></span></span>"].concat());
        if let Some(line) = line {
            let said = state.get_attribute("data-away").unwrap_or_default();
            if let Some(text) = line.last_element_child() {
                text.set_text_content(Some(&said.replace("__", &day)));
            }
            let _ = state.append_child(&line);
        }
    });
}
