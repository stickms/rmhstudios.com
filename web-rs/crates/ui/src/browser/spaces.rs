//! /spaces/$id: the room's hub (chat, reactions, who is listening, the pin, slow mode) and its voice, which the call
//! code holds (`browser/call/group`): the page asks it as any framed page does, with a message.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Map, Value, json};
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlInputElement, HtmlSelectElement, MessageEvent};

use super::call::peer;
use super::dom::{esc, find, set_attr};
use super::lazy::PostAsk;
use super::post_menu::Subject;
use super::socket::{Auth, Heard, Socket};
use super::{api, lazy, listen, motion, stay};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::islands::toast;

#[derive(Default)]
struct Held {
    socket: Option<Socket>,
    connected: bool,
    /// Epoch ms until which slow mode holds the composer.
    blocked: f64,
    cooldown: f64,
    auto: bool,
    reason: String,
    ticking: Option<IntervalHandle>,
    /// The open room's call, when there is one, and whether the reader is in it.
    call: Option<String>,
    heard_voice: bool,
}

#[derive(Clone)]
struct Room {
    page: Element,
    id: String,
    member: bool,
    held: Rc<RefCell<Held>>,
}

pub fn attach() {
    let Ok(Some(page)) = document().query_selector("[data-space]") else { return };
    let room = Room {
        id: page.get_attribute("data-space").unwrap_or_default(),
        member: page.get_attribute("data-viewer").is_some_and(|v| !v.is_empty()),
        page: page.clone(),
        held: Rc::default(),
    };
    wire(&room);
    if status(&room) == "ENDED" {
        return;
    }
    connect(&room);
    voice(&room);
}

fn status(room: &Room) -> String {
    room.page.get_attribute("data-status").unwrap_or_default()
}

fn set_status(room: &Room, status: &str) {
    set_attr(&room.page, "data-status", Some(status));
    // A room that has not started keeps the words the server drew.
    if status == "SCHEDULED" {
        return;
    }
    if let Some(none) = find::<Element>(&room.page, "[data-none]") {
        let empty = find::<Element>(&room.page, "[data-lines]").is_none_or(|l| l.child_element_count() == 0);
        let said = if status == "ENDED" { "data-ended" } else { "data-live" };
        if empty && let Some(words) = none.get_attribute(said) {
            none.set_text_content(Some(&words));
        }
    }
}

fn disable(element: &Element, yes: bool) {
    set_attr(element, "disabled", yes.then_some(""));
}

fn emit(room: &Room, name: &str, data: Value) -> bool {
    let socket = room.held.borrow().socket.clone();
    socket.is_some_and(|s| s.emit(name, &data))
}

fn connect(room: &Room) {
    let Some(body) = document().body() else { return };
    let (Some(origin), Some(protocol)) = (body.get_attribute("data-hub"), body.get_attribute("data-hub-protocol"))
    else {
        return;
    };
    let auth: Auth = Box::new(|| {
        Box::pin(async {
            let session = api::get::<Value>("/api/auth/get-session").await.unwrap_or_default();
            let token = session["session"]["token"].clone();
            Map::from_iter(token.is_string().then(|| ("token".into(), token)))
        })
    });
    let held = room.clone();
    let socket = Socket::open(&origin, "/socket/", protocol, auth, move |_, heard| match heard {
        // Every connect, reconnects included: the hub forgot this socket's room.
        Heard::Connected { .. } => {
            held.held.borrow_mut().connected = true;
            emit(&held, "space:join", json!({ "spaceId": held.id }));
            composer(&held);
        }
        Heard::Lost => {
            held.held.borrow_mut().connected = false;
            if let Some(end) = find::<Element>(&held.page, "[data-act=end]") {
                disable(&end, false);
            }
            composer(&held);
        }
        Heard::Event(name, data) => heard_event(&held, &name, &data),
    });
    room.held.borrow_mut().socket = Some(socket);
}

fn heard_event(room: &Room, name: &str, data: &Value) {
    match name {
        "space:state" => {
            let people = data["audience"].as_array().cloned().unwrap_or_default();
            audience(room, &people, data["audienceCount"].as_u64().unwrap_or(people.len() as u64));
            pinned(room, &data["pinned"]);
            if let Some(status) = data["status"].as_str() {
                set_status(room, status);
            }
        }
        "space:message" => line(room, data),
        "space:reaction" => {
            if let Some(emoji) = data["emoji"].as_str() {
                burst(room, emoji);
            }
        }
        "space:pinned" => pinned(room, &data["pinned"]),
        "space:ended" => {
            set_status(room, "ENDED");
            toast::info(use_t("site").s("space-ended", "This Space has ended"));
        }
        "safety:slowmode:space:state" => {
            {
                let mut held = room.held.borrow_mut();
                held.cooldown = data["cooldownMs"].as_f64().unwrap_or(0.0);
                held.auto = data["autoEngaged"] == true;
            }
            slow(room);
        }
        "safety:slowmode:space:rejected" => {
            {
                let mut held = room.held.borrow_mut();
                held.reason = data["reason"].as_str().unwrap_or_default().to_owned();
                held.blocked = if held.reason == "cooldown" {
                    js_sys::Date::now() + data["retryInMs"].as_f64().unwrap_or(0.0)
                } else {
                    0.0
                };
            }
            tick(room);
        }
        "space:error" => {
            if let Some(end) = find::<Element>(&room.page, "[data-act=end]") {
                disable(&end, false);
            }
            if let Some(message) = data["message"].as_str() {
                toast::error(message);
            }
        }
        _ => {}
    }
}

fn face(name: &str, image: &str) -> String {
    let initial: String = name.trim().chars().next().map_or_else(|| "?".to_owned(), |c| c.to_uppercase().collect());
    if image.is_empty() || image == "/images/social/default_avatar.png" {
        return ["<span class=\"sp-face\" aria-hidden=\"true\"><span>", &esc(&initial), "</span></span>"].concat();
    }
    let src = crate::avatar::proxied(image, 64);
    ["<span class=\"sp-face\" aria-hidden=\"true\"><img alt=\"\" src=\"", &esc(&src), "\"></span>"].concat()
}

fn audience(room: &Room, people: &[Value], count: u64) {
    if let Some(figure) = find::<Element>(&room.page, "[data-count]") {
        figure.set_text_content(Some(&count.to_string()));
    }
    let Some(list) = find::<Element>(&room.page, "[data-people]") else { return };
    let player = use_t("site").s("space-player", "Player");
    let html: String = people
        .iter()
        .take(24)
        .map(|p| {
            let name = p["name"].as_str().unwrap_or(player);
            ["<li title=\"", &esc(name), "\">", &face(name, p["image"].as_str().unwrap_or_default()), "</li>"].concat()
        })
        .collect();
    list.set_inner_html(&html);
}

fn line(room: &Room, data: &Value) {
    let (Some(list), Some(log)) =
        (find::<Element>(&room.page, "[data-lines]"), find::<Element>(&room.page, "[data-log]"))
    else {
        return;
    };
    let player = list.get_attribute("data-player").unwrap_or_default();
    let name = data["name"].as_str().filter(|n| !n.is_empty()).unwrap_or(&player);
    // A reader who has scrolled up to read is left where they are.
    let at_foot = log.scroll_height() - log.scroll_top() - log.client_height() < 60;
    let html = [
        "<li class=\"sp-new\">",
        &face(name, data["image"].as_str().unwrap_or_default()),
        "<p><b dir=\"auto\">",
        &esc(name),
        "</b> <span dir=\"auto\">",
        &esc(data["body"].as_str().unwrap_or_default()),
        "</span></p></li>",
    ]
    .concat();
    let _ = list.insert_adjacent_html("beforeend", &html);
    while list.child_element_count() > 200 {
        if let Some(first) = list.first_element_child() {
            first.remove();
        }
    }
    if let Some(none) = find::<Element>(&room.page, "[data-none]") {
        set_attr(&none, "hidden", Some(""));
    }
    if at_foot {
        log.set_scroll_top(log.scroll_height());
    }
}

/// A reaction rising over the chat. Under Still there is none.
fn burst(room: &Room, emoji: &str) {
    if motion::motion_still() {
        return;
    }
    let Some(sky) = find::<Element>(&room.page, "[data-bursts]") else { return };
    if sky.child_element_count() > 24 {
        return;
    }
    let left = 10.0 + js_sys::Math::random() * 80.0;
    let Ok(rising) = document().create_element("span") else { return };
    rising.set_text_content(Some(emoji));
    set_attr(&rising, "style", Some(&format!("left:{left:.0}%")));
    let _ = sky.append_child(&rising);
    set_timeout(move || rising.remove(), Duration::from_millis(1800));
}

fn pinned(room: &Room, pin: &Value) {
    let Some(held) = find::<Element>(&room.page, "[data-pinned]") else { return };
    let (Some(kind), Some(to)) = (pin["kind"].as_str(), pin["ref"].as_str()) else {
        set_attr(&held, "hidden", Some(""));
        held.set_inner_html("");
        return;
    };
    let (label, href) = match kind {
        "url" => ("data-link", to.to_owned()),
        "post" => ("data-post", super::localized(&["/post/", to].concat())),
        _ => ("data-tube", super::localized(&["/rmhtube/", to].concat())),
    };
    // A pin is a stranger's address: only a web one is made a link.
    let safe = kind != "url" || to.starts_with("https://") || to.starts_with("http://");
    let out = if kind == "url" { " target=\"_blank\" rel=\"noopener noreferrer nofollow\"" } else { "" };
    let link = if safe {
        ["<a href=\"", &esc(&href), "\"", out, ">", &esc(to), "</a>"].concat()
    } else {
        ["<span>", &esc(to), "</span>"].concat()
    };
    let label = held.get_attribute(label).unwrap_or_default();
    held.set_inner_html(
        &["<p class=\"sp-pin-label\">", &markup(Icon::Pin, ""), "<span>", &esc(&label), "</span></p>", &link].concat(),
    );
    let _ = held.remove_attribute("hidden");
}

fn composer(room: &Room) {
    let Some(input) = find::<HtmlInputElement>(&room.page, "[data-say] input") else { return };
    let Some(send) = find::<Element>(&room.page, "[data-say] button") else { return };
    let (connected, blocked) = {
        let held = room.held.borrow();
        (held.connected, held.blocked > js_sys::Date::now())
    };
    input.set_disabled(!connected);
    disable(&send, !connected || !room.member || blocked || input.value().trim().is_empty());
}

/// The strip above the composer: the wait after a refusal, the cooldown everyone has, and the host's choice of it.
fn slow(room: &Room) {
    let Some(strip) = find::<Element>(&room.page, "[data-slow]") else { return };
    let words: Value = strip.get_attribute("data-slow").and_then(|w| serde_json::from_str(&w).ok()).unwrap_or_default();
    let word = |name: &str| words[name].as_str().unwrap_or_default().to_owned();
    let (left, cooldown, auto, newcomer) = {
        let held = room.held.borrow();
        let left = ((held.blocked - js_sys::Date::now()) / 1000.0).ceil().max(0.0);
        (left, (held.cooldown / 1000.0).round(), held.auto, held.reason == "new-account")
    };
    let active = cooldown > 0.0 || auto;
    let said = if newcomer && left == 0.0 {
        word("new")
    } else if left > 0.0 {
        word("wait").replace("{{seconds}}", &left.to_string())
    } else if active {
        word("active").replace("{{seconds}}", &cooldown.max(if auto { 10.0 } else { 0.0 }).to_string())
    } else {
        word("off")
    };
    if let Some(out) = find::<Element>(&strip, "[data-slow-said]") {
        out.set_text_content(Some(&said));
    }
    if let Some(select) = find::<HtmlSelectElement>(&strip, "select") {
        select.set_value(&cooldown.to_string());
    }
    let host = room.page.get_attribute("data-host").as_deref() == Some("true");
    set_attr(&strip, "hidden", (!active && !host && left == 0.0 && !newcomer).then_some(""));
}

/// Counts a wait down.
fn tick(room: &Room) {
    slow(room);
    composer(room);
    if room.held.borrow().ticking.is_some() {
        return;
    }
    let held = room.clone();
    let every = set_interval_with_handle(
        move || {
            slow(&held);
            composer(&held);
            if held.held.borrow().blocked <= js_sys::Date::now()
                && let Some(ticking) = held.held.borrow_mut().ticking.take()
            {
                ticking.clear();
            }
        },
        Duration::from_millis(250),
    );
    room.held.borrow_mut().ticking = every.ok();
}

fn wire(room: &Room) {
    let held = room.clone();
    listen(&room.page, "click", false, move |event| {
        let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        let Ok(Some(button)) = target.closest("button") else { return };
        if let Some(emoji) = button.get_attribute("data-react") {
            if emit(&held, "space:react", json!({ "spaceId": held.id, "emoji": emoji })) {
                burst(&held, &emoji);
            }
            return;
        }
        match button.get_attribute("data-act").as_deref() {
            Some("live") => go_live(&held, button),
            Some("end") => end(&held, button),
            Some("unpin") => {
                emit(&held, "space:pin", json!({ "spaceId": held.id, "pinned": null }));
            }
            Some("voice") => speak(&held),
            Some("moderate") => moderate(&held, &button),
            _ => {}
        }
    });
    let held = room.clone();
    listen(&room.page, "input", false, move |_| composer(&held));
    let held = room.clone();
    listen(&room.page, "change", false, move |event| {
        let chosen = event.target().and_then(|t| t.dyn_into::<HtmlSelectElement>().ok());
        if let Some(select) = chosen.filter(|s| s.has_attribute("data-slow-set")) {
            let seconds: u32 = select.value().parse().unwrap_or(0);
            emit(&held, "safety:slowmode:space:set", json!({ "spaceId": held.id, "seconds": seconds }));
        }
    });
    let held = room.clone();
    listen(&room.page, "submit", false, move |event| {
        event.prevent_default();
        let Some(form) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        let Some(input) = find::<HtmlInputElement>(&form, "input") else { return };
        let words = input.value().trim().to_owned();
        if words.is_empty() {
            return;
        }
        let sent = if form.has_attribute("data-pin") {
            emit(&held, "space:pin", json!({ "spaceId": held.id, "pinned": { "kind": "url", "ref": words } }))
        } else {
            let free = held.member && held.held.borrow().blocked <= js_sys::Date::now();
            free && emit(&held, "space:chat", json!({ "spaceId": held.id, "body": words }))
        };
        if sent {
            input.set_value("");
            composer(&held);
        }
    });
    if let Some(log) = find::<Element>(&room.page, "[data-log]") {
        log.set_scroll_top(log.scroll_height());
    }
    let held = room.clone();
    listen(&window(), "pagehide", false, move |_| {
        emit(&held, "space:leave", json!({ "spaceId": held.id }));
    });
}

/// A site admin's remove or edit. A room that is gone leaves for the list.
fn moderate(room: &Room, button: &Element) {
    let title = button.get_attribute("data-title").unwrap_or_default();
    let done: Box<dyn Fn(&str)> = Box::new(|action| {
        if action == "remove" {
            stay::go(&super::localized("/spaces"));
        } else {
            let _ = window().location().reload();
        }
    });
    let subject = Subject { kind: "space", id: room.id.clone(), removed: false };
    spawn_local(async move {
        let _ = lazy::post_ask(PostAsk::Moderate(subject, title, done)).await;
    });
}

fn go_live(room: &Room, button: Element) {
    disable(&button, true);
    let room = room.clone();
    spawn_local(async move {
        let path = ["/api/spaces/", &room.id, "/start"].concat();
        match api::act::<serde::de::IgnoredAny>("POST", &path).await {
            Ok(_) => {
                // The socket stays as it is: going live does not leave the room.
                set_status(&room, "LIVE");
                toast::success(use_t("site").s("space-now-live", "You are live"));
                emit(&room, "space:join", json!({ "spaceId": room.id }));
                voice(&room);
            }
            Err(error) => {
                disable(&button, false);
                toast::error(error.message.unwrap_or_else(|| "Failed to start".to_owned()));
            }
        }
    });
}

/// The end is the hub's to say: the button waits for it, so that a refusal can still arrive.
fn end(room: &Room, button: Element) {
    if !room.held.borrow().connected {
        toast::error(use_t("site").s("space-end-offline", "Not connected. Try again in a moment."));
        return;
    }
    disable(&button, true);
    emit(room, "space:end", json!({ "spaceId": room.id }));
}

/// Where a message to the call code goes: this window, or the one that holds a call round it.
fn ask(message: Value) {
    let own = window();
    let target = if stay::framed() { own.parent().ok().flatten().unwrap_or(own) } else { own };
    if let Ok(origin) = window().location().origin() {
        let _ = target.post_message(&peer::js(&message), &origin);
    }
}

fn lookup(room: &Room) {
    let read = |name: &str| room.page.get_attribute(name).unwrap_or_default();
    ask(json!({ "type": "rmh:room-lookup", "origin": read("data-origin"), "originId": read("data-origin-id") }));
}

/// The open voice room of a live space, for a member.
fn voice(room: &Room) {
    if !room.member || status(room) != "LIVE" || !peer::supported() {
        return;
    }
    let held = room.clone();
    listen(&window(), "message", false, move |event| {
        let event = event.unchecked_into::<MessageEvent>();
        if window().location().origin().is_ok_and(|own| own == event.origin()) {
            let data = peer::value(&event.data());
            if data["type"] == "rmh:room" {
                drawn(&held, &data["payload"]);
            }
        }
    });
    let held = room.clone();
    listen(&window(), "focus", false, move |_| lookup(&held));
    let held = room.clone();
    spawn_local(async move {
        if !stay::framed() {
            let _ = lazy::calls().await;
        }
        // The call socket takes a moment to join: ask until it answers.
        retry(held, 0);
    });
}

fn retry(room: Room, tried: u32) {
    if room.held.borrow().heard_voice || tried >= 10 {
        return;
    }
    lookup(&room);
    set_timeout(move || retry(room, tried + 1), Duration::from_millis(1000));
}

fn drawn(room: &Room, state: &Value) {
    let ours = room.page.get_attribute("data-origin-id").unwrap_or_default();
    if state["originId"].as_str() != Some(&ours) {
        return;
    }
    let Some(strip) = find::<Element>(&room.page, "[data-voice]") else { return };
    let words: Value =
        strip.get_attribute("data-voice").and_then(|w| serde_json::from_str(&w).ok()).unwrap_or_default();
    let word = |name: &str| words[name].as_str().unwrap_or_default().to_owned();
    let call = state["callId"].as_str().map(str::to_owned);
    let count = state["participantCount"].as_u64().unwrap_or(0);
    let people = state["participants"].as_array().cloned().unwrap_or_default();
    let viewer = room.page.get_attribute("data-viewer").unwrap_or_default();
    let inside = people.iter().any(|p| p["userId"].as_str() == Some(&viewer));
    let full = count >= 8;
    {
        let mut held = room.held.borrow_mut();
        held.call = call.clone();
        held.heard_voice = true;
    }
    let said = match &call {
        None => word("empty"),
        Some(_) if full => word("full"),
        Some(_) => word(if count == 1 { "one" } else { "many" }).replace("{{count}}", &count.to_string()),
    };
    if let Some(out) = find::<Element>(&strip, "[data-voice-said]") {
        out.set_text_content(Some(&said));
    }
    if let Some(faces) = find::<Element>(&strip, "[data-voice-faces]") {
        let html: String = people
            .iter()
            .take(4)
            .map(|p| face(p["name"].as_str().unwrap_or_default(), p["image"].as_str().unwrap_or_default()))
            .collect();
        faces.set_inner_html(&html);
    }
    if let Some(out) = find::<Element>(&strip, "[data-voice-in]") {
        out.set_text_content(inside.then(|| word("in")).as_deref());
    }
    if let Some(button) = find::<Element>(&strip, "[data-act=voice]") {
        button.set_text_content(Some(&word(if call.is_some() { "join" } else { "start" })));
        set_attr(&button, "hidden", inside.then_some(""));
        disable(&button, full);
    }
    let _ = strip.class_list().remove_1("sp-waiting");
}

fn speak(room: &Room) {
    let call = room.held.borrow().call.clone();
    match call {
        Some(call) => ask(json!({ "type": "rmh:group-join", "callId": call })),
        None => {
            let read = |name: &str| room.page.get_attribute(name).unwrap_or_default();
            ask(
                json!({ "type": "rmh:group-start", "origin": read("data-origin"), "originId": read("data-origin-id") }),
            );
        }
    }
}
