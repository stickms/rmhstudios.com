//! The cards, pins, timer and pictures of a conversation, and keeping a message that is no longer on the latest page
//! true: a change to it is asked for with the page it is on.

use std::time::Duration;

use leptos::prelude::set_timeout;
use leptos::task::spawn_local;
use serde_json::{Value, json};
use web_sys::{Element, ScrollIntoViewOptions, ScrollLogicalPosition};

use super::{Held, asked, dress, older, refresh, row_of, set_attr, visible};
use crate::address::segment;
use crate::browser::dom::{all, find};
use crate::browser::{api, document};
use crate::islands::toast;

/// The server's page of rows: a row with fewer than this many after it is on the latest one.
const PAGE: usize = 50;

/// The message a page holding `id` can be asked from, when `id` is too old for the latest page.
pub(super) fn after(talk: &Held, id: &str) -> Option<String> {
    let rows: Vec<Element> = all(&talk.root, ".talk-rows li[data-id]");
    let at = rows.iter().position(|r| r.get_attribute("data-id").as_deref() == Some(id))?;
    (rows.len() - at > PAGE).then(|| rows[at + 1].get_attribute("data-id")).flatten()
}

/// Something about message `id` changed; `after` is what [`after`] said before anything was touched.
pub(super) async fn changed(talk: Held, id: String, after: Option<String>) {
    let Some(next) = after else {
        refresh(talk).await;
        return;
    };
    let Some(holder) = asked(&talk, &["&older=", &segment(&next)].concat()).await else { return };
    let fresh =
        all::<Element>(&holder, "li[data-id]").into_iter().find(|r| r.get_attribute("data-id").as_deref() == Some(&id));
    match (row_of(&talk, &id), fresh) {
        (Some(old), Some(new)) => {
            let _ = old.replace_with_with_node_1(&new);
        }
        (Some(old), None) => old.remove(),
        (None, Some(new)) => {
            if let (Some(list), Some(before)) = (talk.within(".talk-rows"), row_of(&talk, &next)) {
                let _ = list.insert_before(&new, Some(&before));
            }
        }
        (None, None) => {}
    }
    dress(&talk);
}

/// The timer, pins and theme as the server has them now.
pub(super) fn extras(talk: &Held, fresh: &Element) {
    let (Some(new), Some(old)) = (find::<Element>(fresh, ".talk-extras"), talk.within(".talk-extras")) else { return };
    if new.get_attribute("data-sig") == old.get_attribute("data-sig") {
        return;
    }
    if find::<Element>(&old, "details[open]").is_some()
        && let Some(details) = find::<Element>(&new, "details")
    {
        let _ = details.set_attribute("open", "");
    }
    let _ = old.replace_with_with_node_1(&new);
    let pinned: Vec<String> =
        all::<Element>(&new, "[data-act=jump]").iter().filter_map(|b| b.get_attribute("data-to")).collect();
    for row in all::<Element>(&talk.root, ".talk-rows li.talk-msg") {
        let id = row.get_attribute("data-id").unwrap_or_default();
        set_attr(&row, "data-pinned", pinned.contains(&id).then_some(""));
    }
}

pub(super) fn pin(talk: &Held, id: String, pinned: bool) {
    let path = talk.chat().path("/pin");
    let talk = talk.clone();
    spawn_local(async move {
        let body = json!({ "messageId": id, "pinned": pinned });
        if api::send::<Value>("POST", &path, &body).await.is_err() {
            toast::error(talk.word("pin-failed"));
        }
        refresh(talk).await;
    });
}

/// A vote in a poll or a tick on a checklist.
pub(super) fn choose(talk: &Held, button: &Element, row: &Element, vote: bool) {
    let (Some(id), Some(index)) =
        (row.get_attribute("data-id"), button.get_attribute("data-index").and_then(|i| i.parse::<u32>().ok()))
    else {
        return;
    };
    if button.has_attribute("disabled") {
        return;
    }
    let _ = button.set_attribute("disabled", "");
    let (kind, body, failed) = if vote {
        ("/vote", json!({ "messageId": id, "optionIdx": index }), "vote-failed")
    } else {
        ("/checklist", json!({ "messageId": id, "index": index }), "tick-failed")
    };
    // A group's polls have an address of their own.
    let (path, body) = if vote && talk.group() {
        let path = talk.path(&["/messages/", &segment(&id), "/vote"].concat());
        (path, json!({ "optionIdx": index }))
    } else {
        (talk.chat().path(kind), body)
    };
    let method = if vote { "POST" } else { "PUT" };
    let (talk, button, next) = (talk.clone(), button.clone(), after(talk, &id));
    spawn_local(async move {
        if api::send::<Value>(method, &path, &body).await.is_err() {
            toast::error(talk.word(failed));
        }
        changed(talk, id, next).await;
        let _ = button.remove_attribute("disabled");
    });
}

/// To a pinned message, carrying history back until it is there.
pub(super) fn jump(talk: &Held, id: String) {
    if let Some(details) = talk.within(".talk-pins") {
        let _ = details.remove_attribute("open");
    }
    seek(talk.clone(), id, 40, None);
}

/// [`jump`], saying `lost` when the message is not to be found.
pub(super) fn jump_or_say(talk: &Held, id: String, lost: String) {
    seek(talk.clone(), id, 40, Some(lost));
}

fn seek(talk: Held, id: String, tries: u32, lost: Option<String>) {
    if let Some(row) = row_of(&talk, &id) {
        let options = ScrollIntoViewOptions::new();
        options.set_block(ScrollLogicalPosition::Center);
        row.scroll_into_view_with_scroll_into_view_options(&options);
        let _ = row.set_attribute("data-found", "");
        set_timeout(move || drop(row.remove_attribute("data-found")), Duration::from_secs(3));
        return;
    }
    let more = talk.within(".talk-older").and_then(|b| b.get_attribute("data-cursor")).is_some_and(|c| !c.is_empty());
    if tries == 0 || !more {
        if let Some(lost) = lost {
            toast::success(lost);
        }
        return;
    }
    older(&talk);
    set_timeout(move || seek(talk, id, tries - 1, lost), Duration::from_millis(400));
}

/// Takes off the page what the timer has ended, and comes back for the next one.
pub(super) fn expire(talk: &Held) {
    if !visible() {
        return;
    }
    let now = js_sys::Date::now();
    let mut next: Option<f64> = None;
    for row in all::<Element>(&talk.root, ".talk-rows li[data-expires]") {
        let at = js_sys::Date::new(&row.get_attribute("data-expires").unwrap_or_default().into()).get_time();
        if at <= now {
            row.remove();
        } else {
            next = Some(next.map_or(at, |n| n.min(at)));
        }
    }
    let mut state = talk.state.borrow_mut();
    if let Some(timer) = state.expiry.take() {
        timer.clear();
    }
    if let Some(at) = next {
        let held = talk.clone();
        let wait = Duration::from_millis((at - now).clamp(500.0, 3_600_000.0) as u64);
        state.expiry = leptos::prelude::set_timeout_with_handle(move || expire(&held), wait).ok();
    }
}

/// A Tenor share page is asked which picture it is.
pub(super) fn tenor(talk: &Held) {
    for link in all::<Element>(&talk.root, ".talk-embed[data-tenor]") {
        let _ = link.remove_attribute("data-tenor");
        let url = link.get_attribute("href").unwrap_or_default();
        spawn_local(async move {
            let path =
                ["/api/gif-oembed?url=", &js_sys::encode_uri_component(&url).as_string().unwrap_or_default()].concat();
            let Ok(found) = api::get::<Value>(&path).await else { return };
            let Some(src) = found["gifUrl"].as_str().filter(|s| s.starts_with("https://")) else { return };
            let Ok(image) = document().create_element("img") else { return };
            let _ = image.set_attribute("src", src);
            let _ = image.set_attribute("alt", "GIF");
            link.set_text_content(None);
            let _ = link.append_child(&image);
        });
    }
}
