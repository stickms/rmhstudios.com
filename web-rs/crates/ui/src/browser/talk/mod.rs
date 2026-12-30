//! The open conversation of /messages/:conversationId: kept true over the message stream, read, carried back through
//! its history, and written in. The server draws every message; what arrives is asked for again and merged by id, so
//! only a message still on its way is drawn here.

mod ai;
mod compose;
mod group;
mod menus;
mod rich;
mod slash;
mod swipe;
mod voice;

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::json;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{CustomEvent, Element, Event, HtmlInputElement, HtmlTextAreaElement, KeyboardEvent};

use super::compose::field;
use super::compose::popover::Popover;
use super::dom::{Listener, all, esc, find, set_attr};
use super::{api, document, lazy, listen, visible, window};
use crate::address::segment;

/// How near the end still counts as reading the newest.
const NEAR: i32 = 90;
/// How long after the last key the other side hears that the writing stopped, and how long theirs is believed.
const STOPPED: Duration = Duration::from_secs(3);
const BELIEVED: Duration = Duration::from_secs(10);

#[derive(Default)]
struct State {
    /// Addresses and descriptions of what goes with the next message.
    images: Vec<(String, String)>,
    gif: Option<(String, String)>,
    uploading: u32,
    editing: Option<String>,
    /// The draft set aside while a message is edited.
    aside: String,
    /// Something arrived while the tab was hidden.
    stale: bool,
    /// The reader is at the newest message.
    stuck: bool,
    loading_older: bool,
    asked: u32,
    typing_sent: bool,
    typing_stop: Option<TimeoutHandle>,
    other_typing: Option<TimeoutHandle>,
    temp: u32,
    recording: Option<voice::Recording>,
    expiry: Option<TimeoutHandle>,
    /// The command chosen in the list over the field, and the member chosen after an `@`.
    command: usize,
    mention: usize,
    /// What the field and the finger on a message are heard by.
    codes: Vec<Listener>,
    swipe: Vec<Listener>,
    /// Waiting to ask for replies and for the rest of the line; the message replies were last asked for.
    replies: Option<TimeoutHandle>,
    ghost: Option<TimeoutHandle>,
    answered: String,
}

pub(super) struct Talk {
    root: Element,
    words: Element,
    state: RefCell<State>,
    menu: Popover,
    /// Bumped when another conversation takes the pane, so late answers are dropped.
    turn: Cell<u32>,
    /// A group's own stream.
    live: RefCell<Option<group::Live>>,
}

pub(super) type Held = Rc<Talk>;

impl Talk {
    fn word(&self, name: &str) -> String {
        self.words.get_attribute(&["data-", name].concat()).unwrap_or_default()
    }

    fn within(&self, selector: &str) -> Option<Element> {
        find(&self.root, selector)
    }

    fn pane(&self, name: &str) -> String {
        self.within(".talk-pane").and_then(|p| p.get_attribute(name)).unwrap_or_default()
    }

    fn id(&self) -> String {
        self.pane("data-id")
    }

    fn group(&self) -> bool {
        self.pane("data-kind") == "group"
    }

    fn chat(&self) -> lazy::Chat {
        lazy::Chat { group: self.group(), id: self.id() }
    }

    fn path(&self, rest: &str) -> String {
        let base = if self.group() { "/api/group-chats/" } else { "/api/messages/" };
        [base, &segment(&self.id()), rest].concat()
    }

    fn field(&self) -> Option<HtmlTextAreaElement> {
        find(&self.root, ".talk-field")
    }
}

pub fn attach() {
    let Some(root) = document().query_selector(".talk").ok().flatten() else { return };
    let Some(template) = find::<web_sys::HtmlTemplateElement>(&root, ".talk-t-words") else { return };
    let Some(words) = template.content().first_element_child() else { return };
    let talk = Rc::new(Talk {
        root: root.clone(),
        words,
        state: RefCell::default(),
        menu: Popover::default(),
        turn: Cell::new(0),
        live: RefCell::default(),
    });
    let held = talk.clone();
    listen(&root, "click", false, move |event| clicked(&held, &event));
    let held = talk.clone();
    listen(&root, "pointerdown", false, move |event| swipe::down(&held, &event));
    let held = talk.clone();
    listen(&root, "input", false, move |event| compose::typed(&held, &event));
    let held = talk.clone();
    listen(&root, "keydown", false, move |event| compose::key(&held, event.unchecked_into::<KeyboardEvent>()));
    let held = talk.clone();
    listen(&root, "change", false, move |event| compose::chose(&held, &event));
    for name in ["paste", "drop", "dragover"] {
        let held = talk.clone();
        listen(&root, name, false, move |event| compose::brought(&held, &event));
    }
    // Neither scrolling nor a picture's load bubbles.
    let held = talk.clone();
    listen(&root, "scroll", true, move |event| {
        if target(&event).is_some_and(|t| t.class_list().contains("talk-thread")) {
            scrolled(&held);
        }
    });
    let held = talk.clone();
    listen(&root, "load", true, move |_| {
        if held.state.borrow().stuck {
            bottom(&held);
        }
    });
    let held = talk.clone();
    listen(&window(), "rmh:messages", false, move |event| heard(&held, &event));
    let held = talk.clone();
    listen(&window(), "rmh:typing", false, move |event| typing(&held, &event));
    let held = talk.clone();
    listen(&document(), "visibilitychange", false, move |_| {
        if visible() {
            group::listen(&held);
            back(&held);
        } else {
            let was = held.live.borrow_mut().take();
            drop(was);
        }
    });
    let held = talk.clone();
    listen(&window(), "online", false, move |_| back(&held));
    let held = talk.clone();
    listen(&window(), "popstate", false, move |_| {
        let path = window().location().pathname().unwrap_or_default();
        match path.rsplit_once(if held.group() { "/groups/" } else { "/messages/" }) {
            Some((_, id)) if id != held.id() => switch(&held, id.to_owned(), false),
            Some(_) => {}
            None => {
                let _ = window().location().reload();
            }
        }
    });
    if let Some(viewport) = window().visual_viewport() {
        let held = talk.clone();
        listen(&viewport, "resize", false, move |_| fit(&held));
    }
    let held = talk.clone();
    listen(&window(), "resize", false, move |_| fit(&held));
    begin(&talk);
}

/// What a conversation needs each time it takes the pane.
fn begin(talk: &Held) {
    talk.state.replace(State { stuck: true, ..State::default() });
    fit(talk);
    dress(talk);
    bottom(talk);
    compose::restore(talk);
    if let Some(field) = talk.field() {
        let (held, input) = (talk.clone(), field.clone());
        // The suggestions say what the field should hold, and leave setting it to us.
        let typed = move |value: String| {
            if input.value() != value {
                input.set_value(&value);
                compose::after(&held);
            }
        };
        let listeners = field::attach_codes(&field, Box::new(typed));
        talk.state.borrow_mut().codes = listeners;
    }
    group::listen(talk);
    if !talk.group() {
        read(talk);
        ai::replies(talk);
        menus::away(talk);
        muted_line(talk);
        their_time(talk);
    }
    menus::scheduled(talk);
    group::arrive(talk);
    if let Some(call) = talk.within("[data-act=call]") {
        let hub = document().body().is_some_and(|b| b.has_attribute("data-hub"));
        set_attr(&call, "hidden", (!hub).then_some(""));
    }
    // A wide window has room to start writing; on a phone the keyboard would cover what was just opened.
    if window().inner_width().ok().and_then(|w| w.as_f64()).unwrap_or_default() >= 900.0
        && let Some(field) = talk.field()
    {
        let _ = field.focus();
    }
}

/// A line under the other person's name, made once and said over.
fn under_name(talk: &Held, kind: &str, words: Option<&str>) {
    let Some(who) = talk.within(".talk-who") else { return };
    let was = find::<Element>(&who, &["[data-line=", kind, "]"].concat());
    let Some(words) = words else {
        if let Some(was) = was {
            was.remove();
        }
        return;
    };
    let line = was.or_else(|| {
        let line = document().create_element("p").ok()?;
        set_attr(&line, "class", Some("talk-state"));
        set_attr(&line, "data-line", Some(kind));
        who.append_child(&line).ok()?;
        Some(line)
    });
    if let Some(line) = line {
        line.set_text_content(Some(words));
    }
}

/// A time in the page's language, and in `zone` where one is named. None for a zone the browser does not know.
fn written(at: &js_sys::Date, options: &[(&str, &str)]) -> Option<String> {
    let lang = document().document_element()?.get_attribute("lang")?;
    let with = js_sys::Object::new();
    for (name, value) in options {
        let _ = js_sys::Reflect::set(&with, &(*name).into(), &(*value).into());
    }
    let call = js_sys::Reflect::get(at, &"toLocaleString".into()).ok()?.dyn_into::<js_sys::Function>().ok()?;
    call.call2(at, &lang.into(), &with).ok()?.as_string()
}

/// Until when this conversation is muted. A time past the year 3000 has no end.
fn muted_line(talk: &Held) {
    let until = talk.within("[data-act=menu]").and_then(|b| b.get_attribute("data-muted"));
    let words = until.and_then(|until| {
        let at = js_sys::Date::new(&until.into());
        if at.get_time() <= js_sys::Date::now() {
            return None;
        }
        if at.get_utc_full_year() >= 3000 {
            return Some(talk.word("muted-forever"));
        }
        let time = written(&at, &[("dateStyle", "medium"), ("timeStyle", "short")])?;
        Some(talk.word("muted-until").replace("{{time}}", &time))
    });
    under_name(talk, "muted", words.as_deref());
}

/// What the clock says where they are, for someone who has shared it.
fn their_time(talk: &Held) {
    let Some(other) = talk.within("[data-act=menu]").and_then(|b| b.get_attribute("data-other")) else { return };
    if other.is_empty() {
        return;
    }
    let (talk, turn) = (talk.clone(), talk.turn.get());
    spawn_local(async move {
        let path = ["/api/profile/", &segment(&other), "/plus"].concat();
        let Ok(said) = api::get::<serde_json::Value>(&path).await else { return };
        if talk.turn.get() != turn {
            return;
        }
        let Some(zone) = said["timezone"].as_str() else { return };
        let options = [("hour", "numeric"), ("minute", "2-digit"), ("timeZone", zone)];
        let Some(time) = written(&js_sys::Date::new_0(), &options) else { return };
        let name = talk.within(".talk-who h1 bdi").and_then(|n| n.text_content()).unwrap_or_default();
        let words = talk.word("local-time").replace("{{time}}", &time).replace("{{name}}", &name);
        under_name(&talk, "time", Some(&words));
    });
}

/// The pane takes what the keyboard leaves.
fn fit(talk: &Held) {
    let Some(viewport) = window().visual_viewport() else { return };
    let top = talk.root.get_bounding_client_rect().top().max(0.0);
    let height = (viewport.height() + viewport.offset_top() - top).round();
    super::dom::set_style(&talk.root, "--talk-h", Some(&super::dom::px(height)));
    if talk.state.borrow().stuck {
        bottom(talk);
    }
}

fn thread(talk: &Held) -> Option<Element> {
    talk.within(".talk-thread")
}

pub(super) fn bottom(talk: &Held) {
    if let Some(thread) = thread(talk) {
        thread.set_scroll_top(thread.scroll_height());
        talk.state.borrow_mut().stuck = true;
    }
    down(talk, false);
}

fn down(talk: &Held, on: bool) {
    if let Some(button) = talk.within(".talk-down") {
        button.set_text_content(Some(&talk.word("new")));
        set_attr(&button, "hidden", (!on).then_some(""));
    }
}

fn scrolled(talk: &Held) {
    let Some(thread) = thread(talk) else { return };
    let stuck = thread.scroll_height() - thread.scroll_top() - thread.client_height() < NEAR;
    talk.state.borrow_mut().stuck = stuck;
    if stuck {
        down(talk, false);
    }
    if thread.scroll_top() < 240 {
        older(talk);
    }
}

/// Times in the reader's own clock, and a day's name where the day turns.
fn dress(talk: &Held) {
    for time in all::<Element>(&talk.root, ".talk-pins time[data-date]") {
        let at = js_sys::Date::new(&time.get_attribute("data-date").unwrap_or_default().into());
        let said = at.to_locale_date_string(super::page_locale().code, &JsValue::UNDEFINED);
        time.set_text_content(said.as_string().as_deref());
    }
    rich::expire(talk);
    rich::tenor(talk);
    let Some(list) = talk.within(".talk-rows") else { return };
    for old in all::<Element>(&list, ".talk-day") {
        old.remove();
    }
    let locale = super::page_locale().code;
    let now = js_sys::Date::new_0();
    let day_of = |date: &js_sys::Date| date.to_date_string().as_string().unwrap_or_default();
    let today = day_of(&now);
    let before = js_sys::Date::new(&JsValue::from_f64(now.get_time() - 86_400_000.0));
    let yesterday = day_of(&before);
    let clock = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&clock, &"hour".into(), &"numeric".into());
    let _ = js_sys::Reflect::set(&clock, &"minute".into(), &"2-digit".into());
    let calendar = js_sys::Object::new();
    for (name, value) in [("month", "short"), ("day", "numeric"), ("year", "numeric")] {
        let _ = js_sys::Reflect::set(&calendar, &name.into(), &value.into());
    }
    let mut last = String::new();
    for row in all::<Element>(&list, "li[data-at]") {
        let at = js_sys::Date::new(&row.get_attribute("data-at").unwrap_or_default().into());
        if let Some(time) = find::<Element>(&row, "time") {
            let said = at.to_locale_time_string_with_options(locale, &clock);
            time.set_text_content(said.as_string().as_deref());
        }
        let day = day_of(&at);
        if day != last {
            let name = if day == today {
                talk.word("today")
            } else if day == yesterday {
                talk.word("yesterday")
            } else {
                at.to_locale_date_string(locale, &calendar).into()
            };
            if let Ok(divider) = document().create_element("li") {
                divider.set_class_name("talk-day");
                divider.set_text_content(Some(&name));
                let _ = list.insert_before(&divider, Some(&row));
            }
            last = day;
        }
    }
}

fn parsed(html: &str) -> Option<Element> {
    let holder = document().create_element("div").ok()?;
    holder.set_inner_html(html);
    Some(holder)
}

/// The pane's part, for one conversation.
fn part_of(talk: &Held, id: &str, rest: &str) -> String {
    let kind = if talk.group() { "&kind=group" } else { "" };
    ["/api/rs/talk?id=", &segment(id), kind, rest].concat()
}

async fn asked(talk: &Held, rest: &str) -> Option<Element> {
    let turn = talk.turn.get();
    let path = part_of(talk, &talk.id(), rest);
    let html = api::part(&path).await.ok()?;
    if talk.turn.get() != turn {
        return None;
    }
    let holder = parsed(&html)?;
    // The conversation is no longer there for this reader: the page says so.
    if find::<Element>(&holder, "[data-missing]").is_some() {
        // Unless its reader is leaving it and is on the way to the list.
        if talk.pane("data-leaving").is_empty() {
            let _ = window().location().reload();
        }
        return None;
    }
    Some(holder)
}

/// The latest rows again, merged by id.
pub(super) async fn refresh(talk: Held) {
    let asked_now = {
        let mut state = talk.state.borrow_mut();
        state.asked += 1;
        state.stale = false;
        state.asked
    };
    let Some(holder) = asked(&talk, "").await else { return };
    if talk.state.borrow().asked != asked_now {
        return;
    }
    let (Some(fresh), Some(list)) = (find::<Element>(&holder, "ol"), talk.within(".talk-rows")) else { return };
    let fresh: Vec<Element> = all(&fresh, "li[data-id]");
    let was_stuck = talk.state.borrow().stuck;
    let held: Vec<Element> = all(&list, "li[data-id]");
    let ids: HashSet<String> = fresh.iter().filter_map(|row| row.get_attribute("data-id")).collect();
    // What the latest page covers and no longer holds was hidden or has gone. A full page may not reach the oldest
    // held row; a short one is the whole conversation.
    let from = (fresh.len() >= 50).then(|| fresh.first().and_then(|r| r.get_attribute("data-at"))).flatten();
    for row in &held {
        let id = row.get_attribute("data-id").unwrap_or_default();
        let at = row.get_attribute("data-at").unwrap_or_default();
        if !ids.contains(&id) && from.as_ref().is_none_or(|from| at >= *from) {
            row.remove();
        }
    }
    let mut theirs = false;
    let mut arrived = false;
    for row in fresh {
        let id = row.get_attribute("data-id").unwrap_or_default();
        let current = held.iter().find(|r| r.is_connected() && r.get_attribute("data-id").as_deref() == Some(&id));
        match current {
            Some(current) => {
                if current.get_attribute("data-sig") != row.get_attribute("data-sig") {
                    let _ = current.replace_with_with_node_1(&row);
                }
            }
            None => {
                let at = row.get_attribute("data-at").unwrap_or_default();
                let after = all::<Element>(&list, "li[data-at]")
                    .into_iter()
                    .find(|r| r.get_attribute("data-at").unwrap_or_default() > at);
                // Those still on their way stay at the end.
                let before = after.or_else(|| find(&list, "li[data-temp]"));
                let _ = row.set_attribute("data-arrived", "");
                let _ = list.insert_before(&row, before.as_deref());
                arrived = true;
                theirs |= !row.class_list().contains("talk-msg--mine");
            }
        }
    }
    if let Some(empty) = find::<Element>(&list, ".talk-empty")
        && find::<Element>(&list, "li[data-id]").is_some()
    {
        empty.remove();
    }
    rich::extras(&talk, &holder);
    dress(&talk);
    if was_stuck {
        bottom(&talk);
    } else if arrived {
        down(&talk, true);
    }
    if theirs {
        other_typing(&talk, false);
        read(&talk);
    }
    ai::replies(&talk);
}

/// Tells the server the conversation was read, while it can be seen.
fn read(talk: &Held) {
    if !visible() {
        talk.state.borrow_mut().stale = true;
        return;
    }
    // A group is marked read by the asking for its messages.
    if talk.group() {
        return super::inbox::pulse();
    }
    let path = talk.path("/read");
    spawn_local(async move {
        if api::act::<serde_json::Value>("POST", &path).await.is_ok() {
            super::inbox::pulse();
        }
    });
}

fn back(talk: &Held) {
    read(talk);
    spawn_local(refresh(talk.clone()));
    spawn_local(side(talk.clone()));
}

/// The list beside, asked again. Its scroll stays.
async fn side(talk: Held) {
    let Some(holder) = asked(&talk, "&side=1").await else { return };
    let (Some(fresh), Some(list)) = (find::<Element>(&holder, "ul"), talk.within(".talk-side .mail-rows")) else {
        return;
    };
    if let Some(nav) = talk.within(".talk-side") {
        let top = nav.scroll_top();
        list.set_inner_html(&fresh.inner_html());
        nav.set_scroll_top(top);
    }
}

/// The stream said something about some conversation.
fn heard(talk: &Held, event: &Event) {
    // A group has its own stream.
    if talk.group() {
        return;
    }
    let data = event.dyn_ref::<CustomEvent>().and_then(|e| e.detail().as_string()).unwrap_or_default();
    let data: serde_json::Value = serde_json::from_str(&data).unwrap_or_default();
    let parts = [&data, &data["mutation"], &data["update"]];
    let about = parts.iter().find_map(|d| d["conversationId"].as_str().or_else(|| d["chatId"].as_str()));
    let changed = parts.iter().find_map(|d| d["messageId"].as_str());
    if about.is_none_or(|id| id == talk.id()) {
        heard_of(talk, changed);
    } else if visible() {
        spawn_local(side(talk.clone()));
    } else {
        talk.state.borrow_mut().stale = true;
    }
}

/// Something about the conversation on screen changed, one message of it perhaps.
fn heard_of(talk: &Held, changed: Option<&str>) {
    if !visible() {
        talk.state.borrow_mut().stale = true;
        return;
    }
    spawn_local(refresh(talk.clone()));
    if let Some(id) = changed
        && let Some(next) = rich::after(talk, id)
    {
        spawn_local(rich::changed(talk.clone(), id.to_owned(), Some(next)));
    }
    spawn_local(side(talk.clone()));
}

fn typing(talk: &Held, event: &Event) {
    let data = event.dyn_ref::<CustomEvent>().and_then(|e| e.detail().as_string()).unwrap_or_default();
    let data: serde_json::Value = serde_json::from_str(&data).unwrap_or_default();
    if data["conversationId"].as_str() == Some(&talk.id())
        && data["senderId"].as_str() != Some(&talk.pane("data-viewer"))
    {
        other_typing(talk, data["isTyping"] == true);
    }
}

fn other_typing(talk: &Held, on: bool) {
    if let Some(timer) = talk.state.borrow_mut().other_typing.take() {
        timer.clear();
    }
    let Some(line) = talk.within(".talk-typing") else { return };
    set_attr(&line, "hidden", (!on).then_some(""));
    if !on {
        return;
    }
    let name = esc(&talk.pane("data-name"));
    line.set_inner_html(
        &[
            "<span class=\"talk-dots\" aria-hidden=\"true\"><i></i><i></i><i></i></span><span><bdi>",
            &name,
            "</bdi> ",
            &esc(&talk.word("typing")),
            "</span>",
        ]
        .concat(),
    );
    if talk.state.borrow().stuck {
        bottom(talk);
    }
    let held = talk.clone();
    talk.state.borrow_mut().other_typing = set_timeout_with_handle(move || other_typing(&held, false), BELIEVED).ok();
}

/// Says that the reader is writing, once, and that they stopped a moment after the last key.
pub(super) fn writing(talk: &Held, on: bool) {
    if talk.group() {
        return;
    }
    let path = talk.path("/typing");
    let send = move |on: bool, path: String| {
        spawn_local(async move {
            let _ = api::send::<serde_json::Value>("POST", &path, &json!({ "isTyping": on })).await;
        });
    };
    let (was, timer) = {
        let mut state = talk.state.borrow_mut();
        (std::mem::replace(&mut state.typing_sent, on), state.typing_stop.take())
    };
    if let Some(timer) = timer {
        timer.clear();
    }
    if on != was {
        send(on, path.clone());
    }
    if on {
        let held = talk.clone();
        talk.state.borrow_mut().typing_stop = set_timeout_with_handle(move || writing(&held, false), STOPPED).ok();
    }
}

/// An earlier page, put above what is being read without moving it.
fn older(talk: &Held) {
    let Some(button) = talk.within(".talk-older") else { return };
    let cursor = button.get_attribute("data-cursor").unwrap_or_default();
    if cursor.is_empty() || std::mem::replace(&mut talk.state.borrow_mut().loading_older, true) {
        return;
    }
    set_attr(&button, "disabled", Some(""));
    let talk = talk.clone();
    spawn_local(async move {
        let holder = asked(&talk, &["&older=", &segment(&cursor)].concat()).await;
        talk.state.borrow_mut().loading_older = false;
        set_attr(&button, "disabled", None);
        let Some(holder) = holder else { return };
        let (Some(page), Some(list), Some(thread)) =
            (find::<Element>(&holder, "ol"), talk.within(".talk-rows"), thread(&talk))
        else {
            return;
        };
        let next = page.get_attribute("data-older").unwrap_or_default();
        set_attr(&button, "data-cursor", Some(&next));
        // Measured before the button goes, which moves everything under it.
        let from_end = thread.scroll_height() - thread.scroll_top();
        set_attr(&button, "hidden", next.is_empty().then_some(""));
        let first = find::<Element>(&list, "li");
        for row in all::<Element>(&page, "li[data-id]") {
            let _ = list.insert_before(&row, first.as_deref());
        }
        dress(&talk);
        thread.set_scroll_top(thread.scroll_height() - from_end);
    });
}

/// Another conversation of the list takes the pane; the list stays where it is.
fn switch(talk: &Held, id: String, push: bool) {
    writing(talk, false);
    voice::cancel(talk);
    talk.menu.close();
    let was = talk.live.borrow_mut().take();
    drop(was);
    talk.turn.set(talk.turn.get() + 1);
    let turn = talk.turn.get();
    let talk = talk.clone();
    spawn_local(async move {
        let group = talk.group();
        let href = [if group { "/groups/" } else { "/messages/" }, &segment(&id)].concat();
        let pane = api::part(&part_of(&talk, &id, "&pane=1")).await.ok();
        if talk.turn.get() != turn {
            return;
        }
        let next = pane.and_then(|html| parsed(&html)).and_then(|holder| find::<Element>(&holder, ".talk-pane"));
        let (Some(next), Some(old)) = (next, talk.within(".talk-pane")) else {
            let _ = window().location().assign(&href);
            return;
        };
        let _ = old.replace_with_with_node_1(&next);
        if push && let Ok(history) = window().history() {
            let _ = history.push_state_with_url(&JsValue::NULL, "", Some(&href));
        }
        for row in all::<Element>(&talk.root, ".talk-side .mail-letter") {
            let here = row.get_attribute("href").as_deref() == Some(&href);
            set_attr(&row, "aria-current", here.then_some("page"));
        }
        begin(&talk);
    });
}

fn target(event: &Event) -> Option<Element> {
    event.target().and_then(|t| t.dyn_into::<Element>().ok())
}

fn clicked(talk: &Held, event: &Event) {
    let Some(at) = target(event) else { return };
    // A row of the list beside opens here.
    if let Ok(Some(link)) = at.closest(".talk-side a.mail-letter") {
        let mouse = event.unchecked_ref::<web_sys::MouseEvent>();
        let elsewhere = mouse.ctrl_key() || mouse.meta_key() || mouse.shift_key() || mouse.alt_key();
        let href = link.get_attribute("href").unwrap_or_default();
        let base = if talk.group() { "/groups/" } else { "/messages/" };
        if !elsewhere && let Some(id) = href.strip_prefix(base).filter(|id| *id != "requests") {
            event.prevent_default();
            if id != talk.id() {
                switch(talk, id.to_owned(), true);
            }
        }
        return;
    }
    let Ok(Some(button)) = at.closest("[data-act]") else { return };
    let act = button.get_attribute("data-act").unwrap_or_default();
    let row = button.closest("li[data-id], li[data-temp]").ok().flatten();
    match act.as_str() {
        "older" => older(talk),
        "command" => slash::complete(talk, &button.get_attribute("data-name").unwrap_or_default()),
        "add" => menus::add(talk, &button),
        "schedule-edit" => menus::edit_scheduled(talk, &button),
        "suggested" => ai::pick(talk, &button),
        "jump" => rich::jump(talk, button.get_attribute("data-to").unwrap_or_default()),
        "unpin" => rich::pin(talk, button.get_attribute("data-to").unwrap_or_default(), false),
        "vote" | "tick" => {
            if let Some(row) = row {
                rich::choose(talk, &button, &row, act == "vote");
            }
        }
        "down" => bottom(talk),
        "call" => call(talk),
        "info" => group::info(talk),
        "options" => menus::sheet(talk, lazy::Sheet::Options),
        "leave" => group::leave(talk),
        "thread" => {
            if let Some(id) = row.and_then(|r| r.get_attribute("data-id")) {
                menus::sheet(talk, lazy::Sheet::Thread { message: id });
            }
        }
        "mention" => group::pick(talk, &button.get_attribute("data-handle").unwrap_or_default()),
        "menu" => menus::conversation(talk, &button),
        "more" => {
            if let Some(row) = row {
                menus::message(talk, &button, &row);
            }
        }
        "react" => {
            if let (Some(row), Some(emoji)) = (row, button.get_attribute("data-emoji")) {
                menus::react(talk, row.get_attribute("data-id").unwrap_or_default(), emoji);
            }
        }
        "retry" => {
            if let Some(row) = row {
                compose::retry(talk, row);
            }
        }
        "discard" => {
            if let Some(row) = row {
                row.remove();
            }
        }
        "send" => compose::send(talk),
        "attach" => {
            if let Some(input) = find::<HtmlInputElement>(&talk.root, ".talk-file") {
                input.click();
            }
        }
        "remove" => compose::remove(talk, &button),
        "stop-editing" => compose::stop_editing(talk),
        "emoji" => menus::emoji(talk, &button),
        "gif" => menus::gif(talk, &button, String::new()),
        "saved" => menus::saved(talk, &button),
        "later" => menus::later(talk, &button),
        "send-now" | "unschedule" => menus::scheduled_act(talk, &act, &button),
        "voice" => voice::start(talk),
        "voice-stop" => voice::stop(talk),
        "voice-cancel" => voice::cancel(talk),
        "voice-send" => voice::send(talk),
        _ => {}
    }
}

/// The calls part, attached to this window, hears it as it hears a framed page.
fn call(talk: &Held) {
    let peer = js_sys::Object::new();
    let message = js_sys::Object::new();
    let set = |object: &js_sys::Object, name: &str, value: &str| {
        let _ = js_sys::Reflect::set(object, &name.into(), &value.into());
    };
    for (name, from) in
        [("id", "data-other"), ("name", "data-name"), ("image", "data-image"), ("handle", "data-handle")]
    {
        let value = talk.pane(from);
        if !value.is_empty() {
            set(&peer, name, &value);
        }
    }
    set(&message, "type", "rmh:call");
    set(&message, "conversationId", &talk.id());
    let _ = js_sys::Reflect::set(&message, &"peer".into(), &peer);
    if let Ok(origin) = window().location().origin() {
        let _ = window().post_message(&message, &origin);
    }
}

/// The text of a row as it was written.
fn text_of(row: &Element) -> String {
    row.get_attribute("data-text").unwrap_or_default()
}

fn row_of(talk: &Held, id: &str) -> Option<Element> {
    all::<Element>(&talk.root, ".talk-rows li[data-id]")
        .into_iter()
        .find(|r| r.get_attribute("data-id").as_deref() == Some(id))
}
