//! /messages/:conversationId: the open conversation beside the cabinet it came from. Theirs are slips of paper lying
//! at the start, yours are letters folded at the end, and the pane is the only thing that scrolls.
//!
//! Every message row is drawn here, on first load and again for whatever arrives, so there is one renderer and it
//! escapes everything. Only `?full=1`, where its chat options live, is React's.

use leptos::prelude::*;
use serde::Deserialize;

use super::messages::{List, Marks, Me, Person, button, face, name_of, now, row};
use super::talk_rich::{self as rich, Meta, Poll};
use super::{Answers, Drawn, Head, Said, drawn};
use crate::address::{Address, segment};
use crate::calc::html::esc;
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::ui::button::Variant;

/// `MESSAGE_MAX_LENGTH` and `MESSAGE_EDIT_WINDOW_MS` (`lib/messages/edit-policy.ts`).
const MAX_LENGTH: &str = "2000";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Thread {
    messages: Vec<Message>,
    #[serde(default)]
    other: Option<Person>,
    #[serde(default)]
    has_more: bool,
    #[serde(default)]
    request: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Message {
    id: String,
    sender_id: String,
    content: String,
    read: bool,
    created_at: String,
    gif_url: Option<String>,
    gif_alt: Option<String>,
    image_urls: Vec<String>,
    image_alts: Vec<String>,
    edited_at: Option<String>,
    deleted_at: Option<String>,
    deleted_by: Option<String>,
    audio_url: Option<String>,
    reactions: Vec<Reaction>,
    kind: Option<String>,
    meta: Option<serde_json::Value>,
    forward_count: u32,
    poll: Option<Poll>,
    expires_at: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Reaction {
    emoji: String,
    user_id: String,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Pref {
    pinned: bool,
    mute_until: Option<String>,
}

fn id_of(address: &Address) -> &str {
    let id = address.param("conversationId");
    if id.is_empty() { address.query("id").unwrap_or_default() } else { id }
}

/// Who is asking, the thread, the list beside it (and the other person), the chat's extras and the two switches.
/// `?older=` asks for an earlier page of the thread and `?side=1` for the list alone.
pub fn asks(address: &Address) -> Vec<String> {
    if address.query("full").is_some() {
        return Vec::new();
    }
    let id = segment(id_of(address));
    let older = address.query("older").map_or_else(String::new, |c| ["?cursor=", &segment(c)].concat());
    vec![
        "/api/auth/get-session".into(),
        ["/api/messages/", &id, "/thread", &older].concat(),
        "/api/messages".into(),
        ["/api/chats/dm/", &id, "/meta"].concat(),
        ["/api/preferences/conversation?scopeKey=dm%3A", &id].concat(),
    ]
}

/// FNV-1a, so the page can tell a row that changed from one that did not.
fn mark(text: &str) -> String {
    let hash = text.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3));
    format!("{hash:x}")
}

fn reactions(rows: &[Reaction], viewer: &str) -> String {
    let mut seen: Vec<(&str, usize, bool)> = Vec::new();
    for r in rows {
        let mine = r.user_id == viewer;
        match seen.iter_mut().find(|(e, ..)| *e == r.emoji) {
            Some(found) => {
                found.1 += 1;
                found.2 |= mine;
            }
            None => seen.push((&r.emoji, 1, mine)),
        }
    }
    if seen.is_empty() {
        return String::new();
    }
    let mut html = String::from("<div class=\"talk-reactions\">");
    for (emoji, count, mine) in seen {
        html += &[
            "<button type=\"button\" class=\"talk-react\" data-act=\"react\" data-emoji=\"",
            &esc(emoji),
            "\" aria-pressed=\"",
            if mine { "true" } else { "false" },
            "\"><span>",
            &esc(emoji),
            "</span> <span>",
            &count.to_string(),
            "</span></button>",
        ]
        .concat();
    }
    html + "</div>"
}

fn time(at: &str) -> String {
    ["<time datetime=\"", &esc(at), "\">", &esc(at.get(11..16).unwrap_or_default()), "</time>"].concat()
}

fn body(m: &Message, author: &str) -> String {
    let t = use_t("feed");
    if m.deleted_at.is_some() {
        let said = if m.deleted_by.as_deref() == Some("moderator") {
            t.s("message-removed-by-moderator", "This message was removed by a moderator")
        } else {
            t.s("message-was-deleted", "This message was deleted")
        };
        return ["<p class=\"talk-gone\">", &markup(Icon::Ban, "size-4"), "<span>", &esc(said), "</span></p>"].concat();
    }
    let mut html = String::new();
    if m.forward_count > 0 {
        html += &["<p class=\"talk-tag\">", &esc(use_t("f-messaging").s("forwarded", "Forwarded")), "</p>"].concat();
    }
    if m.meta.as_ref().is_some_and(|meta| meta["auto"] == "away") {
        html +=
            &["<p class=\"talk-tag\">", &esc(use_t("away-message").s("automatic-reply", "Automatic reply")), "</p>"]
                .concat();
    }
    let card = m.kind.as_deref().and_then(|k| rich::card(k, m.meta.as_ref(), m.poll.as_ref(), author));
    if let Some(card) = card {
        return html + &card;
    }
    if let Some(src) = m.audio_url.as_deref() {
        html +=
            &["<audio class=\"talk-voice\" controls preload=\"metadata\" src=\"", &esc(src), "\"></audio>"].concat();
    }
    let embeds = rich::embeds(&m.content);
    let words = rich::words_without(&m.content, &embeds);
    if !words.trim().is_empty() {
        html += &["<p class=\"talk-words\" dir=\"auto\">", &esc(&words), "</p>"].concat();
    }
    html += &rich::drawn_embeds(&embeds);
    if !m.image_urls.is_empty() {
        html += if m.image_urls.len() > 1 {
            "<div class=\"talk-shots talk-shots--many\">"
        } else {
            "<div class=\"talk-shots\">"
        };
        for (i, url) in m.image_urls.iter().enumerate() {
            let alt = m.image_alts.get(i).map(String::as_str).unwrap_or_default();
            let named = if alt.is_empty() { use_t("notifications-inbox").s("talk-image", "Image") } else { alt };
            html += &[
                "<a href=\"",
                &esc(url),
                "\" target=\"_blank\" rel=\"noopener\"><img src=\"",
                &esc(url),
                "\" data-alt=\"",
                &esc(alt),
                "\" alt=\"",
                &esc(named),
                "\" loading=\"lazy\" width=\"240\" height=\"180\"></a>",
            ]
            .concat();
        }
        html += "</div>";
    }
    if let Some(gif) = m.gif_url.as_deref() {
        let alt = m.gif_alt.as_deref().filter(|a| !a.is_empty()).unwrap_or("GIF");
        html += &[
            "<img class=\"talk-gif\" src=\"",
            &esc(gif),
            "\" alt=\"",
            &esc(alt),
            "\" loading=\"lazy\" height=\"200\">",
        ]
        .concat();
    }
    html
}

struct Who<'a> {
    viewer: &'a str,
    other: &'a str,
    saved: bool,
    pinned: Vec<&'a str>,
}

/// One message. `last` is the viewer's newest, the one that may say Seen.
fn message(m: &Message, who: &Who, last: bool) -> String {
    let t = use_t("feed");
    let line = matches!(m.kind.as_deref(), Some("system" | "tip"));
    if line {
        let (icon, said) = rich::line(m.meta.as_ref(), &m.content, who.viewer, who.other);
        return [
            "<li class=\"talk-line\" data-id=\"",
            &esc(&m.id),
            "\" data-at=\"",
            &esc(&m.created_at),
            "\" data-sig=\"0\"><p dir=\"auto\">",
            &markup(icon, "size-4"),
            " ",
            &esc(&said),
            "</p></li>",
        ]
        .concat();
    }
    let mine = m.sender_id == who.viewer;
    let gone = m.deleted_at.is_some();
    let name = if mine { t.s("you-label", "You") } else { who.other };
    let mut meta = ["<span class=\"sr-only\"><bdi>", &esc(name), "</bdi>, </span>", &time(&m.created_at)].concat();
    if m.edited_at.is_some() && !gone {
        meta += &["<span>", &esc(t.s("edited", "edited")), "</span>"].concat();
    }
    if mine && last && m.read && !who.saved && !gone {
        meta +=
            &["<span class=\"talk-seen\">", &markup(Icon::CheckCheck, "size-4"), &esc(t.s("seen", "Seen")), "</span>"]
                .concat();
    }
    let rest = [
        "<div class=\"talk-slip\">",
        &body(m, name),
        "</div><button type=\"button\" class=\"talk-more\" data-act=\"more\" aria-haspopup=\"menu\" aria-label=\"",
        &esc(t.s("message-actions", "Message actions")),
        "\">",
        &markup(Icon::MoreHorizontal, "size-4"),
        "</button><p class=\"talk-meta\">",
        &meta,
        "</p>",
        &reactions(&m.reactions, who.viewer),
    ]
    .concat();
    let pinned = who.pinned.contains(&m.id.as_str());
    [
        "<li class=\"talk-msg",
        if mine { " talk-msg--mine" } else { "" },
        "\" data-id=\"",
        &esc(&m.id),
        "\" data-at=\"",
        &esc(&m.created_at),
        "\" data-sig=\"",
        &mark(&rest),
        if pinned { "p" } else { "" },
        "\"",
        if pinned { " data-pinned" } else { "" },
        &m.expires_at.as_deref().map_or_else(String::new, |at| [" data-expires=\"", &esc(at), "\""].concat()),
        if gone { " data-gone" } else { "" },
        if m.audio_url.is_some() { " data-voice" } else { "" },
        // Words and pictures can be passed on; a card, a voice note and a retraction cannot.
        &if gone || m.audio_url.is_some() || m.kind.as_deref().is_some_and(|k| k != "text") {
            String::new()
        } else {
            [" data-forward=\"", &m.forward_count.to_string(), "\""].concat()
        },
        " data-text=\"",
        &esc(&m.content),
        "\">",
        &rest,
        "</li>",
    ]
    .concat()
}

/// Where an earlier page starts from: the oldest message of this one. (Not the answer's `nextCursor`, which an app
/// without the fix of 2026-12-29 gives as the newest.)
fn older(thread: &Thread) -> &str {
    thread.messages.first().filter(|_| thread.has_more).map_or("", |m| &m.id)
}

/// The rows of one page of the thread.
fn rows(thread: &Thread, who: &Who) -> String {
    let last = thread.messages.iter().rev().find(|m| m.sender_id == who.viewer).map(|m| m.id.as_str());
    thread.messages.iter().map(|m| message(m, who, Some(m.id.as_str()) == last)).collect()
}

struct Open {
    viewer: String,
    thread: Thread,
    list: List,
    meta: Meta,
    pref: Pref,
}

impl Open {
    /// The other side, as the thread names them; an app from before 2026-12-29 says it only in the list.
    fn other(&self, id: &str) -> Option<&Person> {
        let listed = || self.list.conversations.iter().find(|c| c.id == id).map(|c| &c.other_user);
        self.thread.other.as_ref().or_else(listed)
    }

    fn who(&self, id: &str) -> Who<'_> {
        let other = self.other(id);
        Who {
            viewer: &self.viewer,
            other: other.map_or("", name_of),
            saved: other.is_some_and(|o| o.id == self.viewer),
            pinned: self.meta.pins.iter().map(|p| p.message_id.as_str()).collect(),
        }
    }
}

/// None when something was not answered: a page load then falls to React, and an open page keeps what it has.
fn open(address: &Address, answers: &Answers) -> Option<Open> {
    let Me { user } = answers.found(0)?;
    let thread: Thread = answers.found(1)?;
    let list: List = answers.found(2)?;
    let meta: Meta = answers.found(3)?;
    let pref: Pref = answers.found(4).unwrap_or_default();
    (!id_of(address).is_empty()).then_some(())?;
    Some(Open { viewer: user?.id, thread, list, meta, pref })
}

/// The thread was answered as not there: a stranger's, a wrong address, or a request still waiting for this reader.
fn missing(answers: &Answers) -> bool {
    matches!(answers.said::<Thread>(1), Some(Said::Missing))
}

fn side(open: &Open, current: &str) -> String {
    let marks = Marks { viewer: open.viewer.clone(), scheduled: Default::default(), replied: Default::default() };
    let now = now();
    let here = ["href=\"/messages/", &esc(&segment(current)), "\""].concat();
    let rows: String = open.list.conversations.iter().map(|c| row(c, &marks, now)).collect();
    rows.replace(&here, &[&here, " aria-current=\"page\""].concat())
}

fn head(open: &Open, id: &str, other: &Person) -> String {
    let t = use_t("feed");
    let n = use_t("notifications-inbox");
    let saved = other.id == open.viewer;
    let name = if saved { use_t("f-messaging").s("saved-messages", "Saved Messages") } else { name_of(other) };
    let handle = other.username.as_deref().filter(|h| !h.is_empty());
    let profile = ["/u/", &segment(handle.unwrap_or(&other.id))].concat();
    let back = [
        "<a class=\"talk-icon talk-back\" href=\"/messages\" aria-label=\"",
        &esc(t.s("back", "Back")),
        "\">",
        &markup(Icon::ArrowLeft, "size-5 rtl:-scale-x-100"),
        "</a>",
    ]
    .concat();
    let title = [
        "<div class=\"talk-who\"><h1><bdi>",
        &esc(name),
        "</bdi>",
        &if other.is_bot {
            [
                "<span class=\"talk-bot\">",
                &markup(Icon::Bot, "size-4"),
                &esc(use_t("f-devplatform").s("automated-hint", "Automated account")),
                "</span>",
            ]
            .concat()
        } else {
            String::new()
        },
        "</h1><p class=\"talk-state\" data-away=\"",
        &esc(use_t("away-message").s("away-until", "Away until {{date}}").replace("{{date}}", "__").as_str()),
        "\">",
        &handle.map_or_else(String::new, |h| ["<span dir=\"ltr\">@", &esc(h), "</span>"].concat()),
        "</p></div>",
    ]
    .concat();
    if saved {
        return [back, title].concat();
    }
    let call = [
        "<button type=\"button\" class=\"talk-icon\" data-act=\"call\" aria-label=\"",
        &esc(n.s("talk-call", "Voice call")),
        "\">",
        &markup(Icon::Phone, "size-5"),
        "</button>",
    ]
    .concat();
    let more = [
        "<button type=\"button\" class=\"talk-icon\" data-act=\"menu\" aria-haspopup=\"menu\" aria-label=\"",
        &esc(t.s("conversation-more", "More for this conversation")),
        "\" data-profile=\"",
        &esc(&profile),
        "\" data-full=\"/messages/",
        &esc(&segment(id)),
        "?full=1\"",
        if open.pref.pinned { " data-pinned" } else { "" },
        &open
            .pref
            .mute_until
            .as_deref()
            .map_or_else(String::new, |until| [" data-muted=\"", &esc(until), "\""].concat()),
        ">",
        &markup(Icon::MoreHorizontal, "size-5"),
        "</button>",
    ]
    .concat();
    [
        &back,
        "<a class=\"talk-face\" href=\"",
        &esc(&profile),
        "\" aria-label=\"",
        &esc(n.s("talk-profile", "View profile")),
        "\">",
        &face(other.image.as_deref(), 44),
        "</a>",
        &title,
        &call,
        &more,
    ]
    .concat()
}

fn icon_act(act: &str, icon: Icon, label: &str, extra: &str) -> String {
    [
        "<button type=\"button\" class=\"talk-icon\" data-act=\"",
        act,
        "\" aria-label=\"",
        &esc(label),
        "\" title=\"",
        &esc(label),
        "\" ",
        extra,
        ">",
        &markup(icon, "size-5"),
        "</button>",
    ]
    .concat()
}

fn composer(request: Option<&str>) -> String {
    let t = use_t("feed");
    let n = use_t("notifications-inbox");
    let requests = use_t("message-requests");
    if request == Some("sent") {
        return [
            "<p class=\"talk-notice\">",
            &esc(requests.s("sent-notice", "Request sent. You can write again if they accept.")),
            "</p>",
        ]
        .concat();
    }
    let asking = request == Some("compose");
    let extras = if asking {
        String::new()
    } else {
        [
            icon_act("attach", Icon::ImagePlus, t.s("menu-add-image", "Add Image"), ""),
            icon_act("gif", Icon::Gif, t.s("menu-add-gif", "Add GIF"), ""),
            icon_act("add", Icon::Plus, n.s("talk-add", "Poll, checklist or dice"), "aria-haspopup=\"menu\""),
            icon_act("voice", Icon::Mic, n.s("talk-voice", "Record a voice note"), ""),
            icon_act("later", Icon::CalendarClock, n.s("talk-later", "Send later"), ""),
        ]
        .concat()
    };
    let notice = if asking {
        [
            "<p class=\"talk-notice\">",
            &esc(requests.s(
                "compose-hint",
                "They cannot be messaged directly. You can send one text message, which they can accept or decline.",
            )),
            "</p>",
        ]
        .concat()
    } else {
        String::new()
    };
    [
        &notice,
        "<div class=\"talk-context\" hidden></div><div class=\"talk-pending\" hidden></div><p class=\"talk-error\" role=\"alert\" hidden></p><textarea class=\"talk-field surface-field\" rows=\"1\" dir=\"auto\" maxlength=\"",
        MAX_LENGTH,
        "\" aria-label=\"",
        &esc(t.s("field-message", "Message")),
        "\" placeholder=\"",
        &esc(t.s("type-a-message", "Type a message...")),
        "\"></textarea><div class=\"talk-tools\">",
        &extras,
        &icon_act("emoji", Icon::Smile, n.s("talk-emoji", "Add an emoji"), ""),
        &icon_act("saved", Icon::Save, use_t("saved-replies").s("menu-label", "Saved replies"), ""),
        "<span class=\"talk-count\" aria-live=\"polite\"></span>",
        &button(Variant::Primary, "send", Some(Icon::Send), t.s("conversation-send", "Send"), "disabled"),
        "</div><input type=\"file\" class=\"talk-file\" accept=\"image/*\" multiple hidden aria-label=\"",
        &esc(t.s("field-attach-images", "Attach images")),
        "\">",
    ]
    .concat()
}

/// The words the browser writes itself.
fn words() -> String {
    let t = use_t("feed");
    let n = use_t("notifications-inbox");
    let pins = use_t("pinned-conversations");
    let push = use_t("message-push");
    let pairs: &[(&str, &str)] = &[
        ("today", t.s("today", "Today")),
        ("yesterday", t.s("yesterday", "Yesterday")),
        ("typing", n.s("talk-typing", "is typing")),
        ("sending", n.s("talk-sending", "Sending")),
        ("failed", t.s("failed-to-send-message", "Failed to send message")),
        ("retry", n.s("talk-retry", "Try again")),
        ("discard", n.s("talk-discard", "Discard")),
        ("upload-failed", t.s("failed-to-upload-image", "Failed to upload image")),
        ("describe", n.s("talk-describe", "Describe this image")),
        ("remove", n.s("talk-remove", "Remove")),
        ("new", n.s("talk-new", "New messages below")),
        ("edit", t.s("message-edit", "Edit")),
        ("editing", n.s("talk-editing", "Editing a message. Press Escape to stop.")),
        ("edit-failed", t.s("message-edit-failed", "Could not edit that message.")),
        ("reply", t.s("dm-reply", "Reply")),
        ("copy", t.s("message-copy", "Copy text")),
        ("hide", t.s("message-delete-for-me", "Delete for me")),
        ("hidden", t.s("message-hidden", "Removed from your copy of this conversation")),
        ("undo", t.s("undo", "Undo")),
        ("hide-failed", t.s("message-hide-failed", "Could not remove that message.")),
        ("unsend", t.s("message-unsend", "Unsend for everyone")),
        ("unsend-title", t.s("message-unsend-title", "Unsend this message?")),
        (
            "unsend-about",
            t.s(
                "message-unsend-description",
                "It will be removed for both of you. A note saying the message was deleted stays in the conversation.",
            ),
        ),
        ("unsend-do", t.s("message-unsend-confirm", "Unsend")),
        ("unsend-failed", t.s("message-unsend-failed", "Could not unsend that message.")),
        ("report", use_t("dm-reports").s("report-message", "Report message")),
        ("more-emoji", t.s("reaction-more", "More emoji")),
        ("react", n.s("talk-react", "React")),
        ("pin", pins.s("pin-to-top", "Pin to top")),
        ("unpin", pins.s("unpin", "Unpin")),
        ("mute-day", n.s("talk-mute-day", "Mute for a day")),
        ("mute-week", n.s("talk-mute-week", "Mute for a week")),
        ("unmute", push.s("unmute", "Turn notifications back on")),
        ("profile", n.s("talk-profile", "View profile")),
        ("block", n.s("talk-block", "Block")),
        ("block-title", n.s("talk-block-title", "Block this person?")),
        ("block-about", n.s("talk-block-about", "They will not be able to message or call you.")),
        ("blocked", t.s("user-blocked", "User blocked")),
        ("full", n.s("talk-full-view", "Open the full view")),
        ("recording", n.s("talk-recording", "Recording")),
        ("stop", n.s("talk-stop", "Stop and listen")),
        ("cancel", t.s("cancel", "Cancel")),
        ("send-voice", n.s("talk-send-voice", "Send voice note")),
        ("mic-denied", n.s("talk-mic-denied", "The microphone is not available.")),
        ("tomorrow", n.s("talk-tomorrow", "Tomorrow at 9:00")),
        ("monday", n.s("talk-monday", "Monday at 9:00")),
        ("when", n.s("talk-when", "Pick a time")),
        ("schedule", n.s("talk-schedule", "Schedule")),
        ("scheduled", n.s("talk-scheduled", "Scheduled")),
        ("send-now", n.s("talk-send-now", "Send now")),
        ("no-replies", n.s("talk-no-replies", "No saved replies yet")),
        ("went-wrong", n.s("talk-went-wrong", "That did not work. Try again.")),
        ("pin-message", use_t("f-messaging").s("pin-message", "Pin message")),
        ("unpin-message", use_t("f-messaging").s("unpin-message", "Unpin message")),
        ("pin-failed", use_t("f-messaging").s("pin-failed", "Could not update the pin")),
        ("vote-failed", use_t("f-messaging").s("poll-vote-failed", "Could not record your vote")),
        ("tick-failed", use_t("f-messaging").s("checklist-tick-failed", "Could not update the checklist")),
    ];
    let mut html = String::from("<template class=\"talk-t-words\"><p");
    for (name, said) in pairs {
        html += &[" data-", name, "=\"", &esc(said), "\""].concat();
    }
    html + "></p></template>"
}

fn empty_rows() -> String {
    ["<li class=\"talk-empty\">", &esc(use_t("feed").s("no-messages-yet", "No messages yet")), "</li>"].concat()
}

/// The conversation itself: what a press on another row of the list swaps.
fn pane(open: &Open, id: &str) -> Option<String> {
    let other = open.other(id)?;
    let who = open.who(id);
    let older = older(&open.thread);
    let rows = rows(&open.thread, &who);
    Some(
        [
            "<section class=\"talk-pane\" data-id=\"",
            &esc(id),
            "\" data-viewer=\"",
            &esc(&open.viewer),
            "\" data-other=\"",
            &esc(&other.id),
            "\" data-name=\"",
            &esc(name_of(other)),
            "\" data-handle=\"",
            &esc(other.username.as_deref().unwrap_or_default()),
            "\" data-image=\"",
            &esc(other.image.as_deref().unwrap_or_default()),
            "\"><header class=\"talk-head\">",
            &head(open, id, other),
            "</header>",
            &rich::extras(&open.meta, &open.viewer, name_of(other)),
            "<div class=\"talk-thread\" tabindex=\"0\" aria-label=\"",
            &esc(use_t("notifications-inbox").s("talk-thread", "Messages in this conversation")),
            "\"><button type=\"button\" class=\"talk-older\" data-act=\"older\" data-cursor=\"",
            &esc(older),
            "\"",
            if older.is_empty() { " hidden" } else { "" },
            ">",
            &esc(use_t("feed").s("load-older-messages", "Load older messages")),
            "</button><ol class=\"talk-rows\" role=\"log\">",
            &if rows.is_empty() { empty_rows() } else { rows },
            "</ol><p class=\"talk-typing\" hidden></p></div><button type=\"button\" class=\"talk-down\" data-act=\"down\" hidden></button><div class=\"talk-scheduled\" hidden></div><div class=\"talk-composer\">",
            &composer(open.thread.request.as_deref()),
            "</div></section>",
        ]
        .concat(),
    )
}

/// What stands in the pane when there is no conversation to show.
fn not_found() -> String {
    let t = use_t("feed");
    [
        "<section class=\"talk-pane talk-pane--none\"><h1>",
        &esc(t.s("conversation-not-found", "Conversation not found")),
        "</h1><a class=\"talk-link\" href=\"/messages\">",
        &esc(use_t("message-requests").s("back-to-messages", "Messages")),
        "</a><a class=\"talk-link\" href=\"/messages/requests\">",
        &esc(use_t("message-requests").s("page-title", "Message requests")),
        "</a></section>",
    ]
    .concat()
}

pub fn page(address: &Address, answers: &Answers) -> Option<Drawn> {
    // The full view is React's: it asked for nothing, which is not the same as a visitor.
    if address.query("full").is_some() {
        return None;
    }
    let title = use_t("notifications-inbox").s("talk-title", "Conversation");
    let about = use_t("notifications-inbox").s("talk-description", "A private conversation on RMH Studios.");
    if answers.0.is_empty() {
        return super::messages::for_a_visitor(address, title, about);
    }
    let id = id_of(address);
    let (pane, side, words) = if missing(answers) {
        (not_found(), String::new(), String::new())
    } else {
        let found = open(address, answers)?;
        (pane(&found, id)?, side(&found, id), words())
    };
    let inbox = use_t("feed").s("inbox-title", "Inbox");
    let html = [
        "<nav class=\"talk-side\" aria-label=\"",
        &esc(inbox),
        "\"><a class=\"talk-side__all\" href=\"/messages\">",
        &markup(Icon::Inbox, "size-5"),
        "<span>",
        &esc(inbox),
        "</span></a><ul class=\"mail-rows\">",
        &side,
        "</ul></nav>",
        &pane,
        &words,
    ]
    .concat();
    let view = view! {
        <div data-slot="site-main-column" class="talk-page mail-page w-full min-w-0">
            <span hidden data-shell-margin="off" data-shell-wide></span>
            <span hidden data-shell-globe="off"></span>
            <div class="talk" inner_html=html></div>
        </div>
    };
    Some(drawn(view)?.with_head(Head {
        title: format!("{title} | RMH Studios"),
        description: about.to_owned(),
        path: address.path.to_string(),
        hidden: true,
        ..Head::default()
    }))
}

/// What the open page asks for again: the latest rows (`?id=`), an earlier page (`&older=`), the list (`&side=1`) or
/// another conversation's whole pane (`&pane=1`). `data-full` sends the reader to React's.
pub fn part(address: &Address, answers: &Answers) -> Option<Drawn> {
    let id = id_of(address);
    let html = if missing(answers) {
        "<div data-missing></div>".to_owned()
    } else {
        let found = open(address, answers)?;
        if address.query("side").is_some() {
            ["<ul>", &side(&found, id), "</ul>"].concat()
        } else if address.query("pane").is_some() {
            pane(&found, id)?
        } else {
            let other = found.other(id)?;
            [
                "<ol data-older=\"",
                &esc(older(&found.thread)),
                "\">",
                &rows(&found.thread, &found.who(id)),
                "</ol>",
                &rich::extras(&found.meta, &found.viewer, name_of(other)),
            ]
            .concat()
        }
    };
    drawn(view! { <div inner_html=html></div> })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_is_words_and_nothing_else() {
        let owner = Owner::new();
        owner.set();
        provide_context(crate::i18n::Locale::ENGLISH);
        let who = Who { viewer: "me", other: "Ada", saved: false, pinned: Vec::new() };
        let m = Message {
            id: "m1".into(),
            sender_id: "them".into(),
            content: "<img onerror=x> & \"q\"".into(),
            created_at: "2026-01-01T10:00:00.000Z".into(),
            ..Message::default()
        };
        let html = message(&m, &who, false);
        assert!(!html.contains("<img onerror"));
        assert!(html.contains("&lt;img onerror=x&gt;"));
    }

    #[test]
    fn the_full_view_is_left_to_react() {
        let owner = Owner::new();
        owner.set();
        provide_context(crate::i18n::Locale::ENGLISH);
        let address =
            Address::matched("/messages/:conversationId", "/messages/c1", Some("full=1")).expect("an address");
        assert!(page(&address, &Answers(Vec::new())).is_none());
    }
}
