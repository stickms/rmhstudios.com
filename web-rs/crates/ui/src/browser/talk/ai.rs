//! The two things the models offer a direct message: three replies to theirs while nothing is written
//! (`components/feed/SmartReplies.tsx`), and the rest of a line, greyed after it, that Tab takes
//! (`hooks/useMessageSuggestion.ts`, `GhostTextArea.tsx`). Both fail without a word.

use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Value, json};
use web_sys::{Element, KeyboardEvent};

use super::{Held, bottom, compose, find, set_attr, text_of};
use crate::browser::api;
use crate::browser::dom::{self, all, esc, set_style};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};

/// As long as `api()` waits for a model.
const WAIT: u32 = 60_000;

fn value(talk: &Held) -> String {
    talk.field().map(|f| f.value()).unwrap_or_default()
}

/// A request is one line to a stranger, and an edit is the writer's own words: neither is helped.
fn quiet(talk: &Held) -> bool {
    talk.state.borrow().editing.is_some() || talk.within(".talk-composer .talk-notice").is_some()
}

/// The message replies would answer: the newest, where it is theirs and says something.
fn answerable(talk: &Held) -> Option<String> {
    let row = all::<Element>(&talk.root, ".talk-rows li[data-id], .talk-rows li[data-temp]").pop()?;
    let theirs = row.class_list().contains("talk-msg") && !row.class_list().contains("talk-msg--mine");
    let said = !row.has_attribute("data-gone") && !text_of(&row).trim().is_empty();
    (theirs && said).then(|| row.get_attribute("data-id")).flatten()
}

fn chips(talk: &Held) -> Option<Element> {
    talk.within(".talk-replies-row")
}

/// Takes the chips off or asks for them, as the thread and the field now are.
pub fn replies(talk: &Held) {
    let target = answerable(talk).filter(|_| value(talk).trim().is_empty() && !quiet(talk));
    if let Some(row) = chips(talk) {
        set_attr(&row, "hidden", target.is_none().then_some(""));
        // Chips for an older message go.
        if target.is_some() && row.get_attribute("data-for") != target {
            row.remove();
        }
    }
    if let Some(timer) = talk.state.borrow_mut().replies.take() {
        timer.clear();
    }
    // Asked for once for each message, whatever came of it.
    let Some(target) = target.filter(|t| talk.state.borrow().answered != *t) else { return };
    let held = talk.clone();
    let turn = talk.turn.get();
    // A beat after it lands, so a burst of messages costs one call.
    let ask = move || {
        held.state.borrow_mut().answered = target.clone();
        spawn_local(async move {
            let body = json!({ "conversationId": held.id() });
            let Ok(said) = api::post_within::<Value>("/api/ai/smart-replies", &body, WAIT).await else { return };
            if held.turn.get() != turn || answerable(&held).as_ref() != Some(&target) || !value(&held).is_empty() {
                return;
            }
            draw(&held, &target, said["replies"].as_array().map_or(&[][..], Vec::as_slice));
        });
    };
    talk.state.borrow_mut().replies = set_timeout_with_handle(ask, Duration::from_millis(800)).ok();
}

fn draw(talk: &Held, target: &str, replies: &[Value]) {
    if let Some(row) = chips(talk) {
        row.remove();
    }
    if replies.is_empty() {
        return;
    }
    let label = use_t("feed").s("smart-replies-label", "Suggested replies");
    let buttons: String = replies
        .iter()
        .filter_map(Value::as_str)
        .map(|r| ["<button type=\"button\" data-act=\"suggested\" dir=\"auto\">", &esc(r), "</button>"].concat())
        .collect();
    let html = [
        "<div class=\"talk-replies-row\" role=\"group\" aria-label=\"",
        &esc(label),
        "\" data-for=\"",
        &esc(target),
        "\">",
        &markup(Icon::Sparkles, "size-4"),
        &buttons,
        "</div>",
    ]
    .concat();
    let Some(field) = talk.field() else { return };
    if let (Some(row), Some(parent)) = (dom::build(&html), field.parent_element()) {
        let _ = parent.insert_before(&row, Some(&field));
    }
    // The row takes room from the thread: the newest message stays in view.
    if talk.state.borrow().stuck {
        bottom(talk);
    }
}

/// A chip fills the field; sending stays the writer's.
pub fn pick(talk: &Held, button: &Element) {
    let text = button.text_content().unwrap_or_default();
    if let Some(row) = chips(talk) {
        row.remove();
    }
    compose::fill(talk, &text);
}

pub fn forget(talk: &Held) {
    if let Some(timer) = talk.state.borrow_mut().ghost.take() {
        timer.clear();
    }
    if let Some(ghost) = talk.within(".talk-ghost") {
        ghost.remove();
    }
}

/// The field changed: what was offered no longer fits, and more is asked for after a pause.
pub fn typed(talk: &Held) {
    forget(talk);
    let draft = value(talk);
    let length = draft.chars().count();
    if draft.trim().chars().count() < 2 || length > 600 || draft.ends_with('\n') || quiet(talk) {
        return;
    }
    let held = talk.clone();
    let turn = talk.turn.get();
    let ask = move || {
        let body = json!({ "draft": draft, "context": context(&held) });
        spawn_local(async move {
            let Ok(said) = api::post_within::<Value>("/api/ai/message-suggest", &body, WAIT).await else { return };
            let offered = said["suggestion"].as_str().unwrap_or_default();
            let offered = offered.split_whitespace().collect::<Vec<_>>().join(" ");
            if held.turn.get() != turn || value(&held) != draft || offered.is_empty() {
                return;
            }
            // A space where the draft ends in a word and the rest begins with one.
            let joins = !draft.ends_with(char::is_whitespace)
                && offered.starts_with(|c: char| c.is_ascii_alphanumeric())
                && draft.ends_with(|c: char| c.is_ascii_alphanumeric() || ".,!?’'\")]".contains(c));
            let offered = if joins { [" ", &offered].concat() } else { offered };
            show(&held, &draft, &offered);
        });
    };
    talk.state.borrow_mut().ghost = set_timeout_with_handle(ask, Duration::from_millis(550)).ok();
}

/// The last twenty things said, as the model is told them.
fn context(talk: &Held) -> Vec<Value> {
    let name = talk.pane("data-name");
    let mut said: Vec<Value> = all::<Element>(&talk.root, ".talk-rows li.talk-msg[data-id]")
        .iter()
        .rev()
        .filter(|row| !row.has_attribute("data-gone") && !text_of(row).trim().is_empty())
        .take(20)
        .map(|row| {
            let author = if row.class_list().contains("talk-msg--mine") { "Me" } else { &name };
            json!({ "author": author, "content": text_of(row) })
        })
        .collect();
    said.reverse();
    said
}

/// A copy of the field laid over it, with the draft unseen and the rest after it.
fn show(talk: &Held, draft: &str, offered: &str) {
    let Some(field) = talk.field() else { return };
    // Only where the caret is at the end is there a place for it.
    if field.selection_start().ok().flatten() != Some(draft.encode_utf16().count() as u32) {
        return;
    }
    let html = [
        "<div class=\"talk-ghost\" aria-hidden=\"true\" dir=\"auto\"><span>",
        &esc(draft),
        "</span><em>",
        &esc(offered),
        "</em></div>",
    ]
    .concat();
    let (Some(ghost), Some(parent)) = (dom::build(&html), field.parent_element()) else { return };
    let _ = parent.insert_before(&ghost, Some(&field));
    for (name, at) in [
        ("top", field.offset_top()),
        ("left", field.offset_left()),
        ("width", field.offset_width()),
        ("height", field.offset_height()),
    ] {
        set_style(&ghost, name, Some(&dom::px(f64::from(at))));
    }
    ghost.set_scroll_top(field.scroll_top());
}

/// Tab, or the arrow that would go past the end, takes what is offered. Whether the key did.
pub fn key(talk: &Held, event: &KeyboardEvent) -> bool {
    let Some(offered) = talk.within(".talk-ghost").and_then(|g| find::<Element>(&g, "em")) else { return false };
    let Some(field) = talk.field() else { return false };
    let draft = field.value();
    let at_end = field.selection_start().ok().flatten() == Some(draft.encode_utf16().count() as u32);
    let rtl = window()
        .get_computed_style(&field)
        .ok()
        .flatten()
        .and_then(|s| s.get_property_value("direction").ok())
        .is_some_and(|d| d == "rtl");
    let forward = if rtl { "ArrowLeft" } else { "ArrowRight" };
    let takes = !event.shift_key() && at_end && (event.key() == "Tab" || event.key() == forward);
    if takes {
        event.prevent_default();
        let text = offered.text_content().unwrap_or_default();
        forget(talk);
        compose::fill(talk, &[draft, text].concat());
    }
    takes
}
