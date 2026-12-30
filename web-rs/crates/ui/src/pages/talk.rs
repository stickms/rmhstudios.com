//! /messages/:conversationId: the open conversation beside the cabinet it came from. Theirs are slips of paper lying
//! at the start, yours are letters folded at the end, and the pane is the only thing that scrolls.
//!
//! Every message row is drawn here, on first load and again for whatever arrives, so there is one renderer and it
//! escapes everything. A group chat (/groups/:id) is the same pane, with names over what others wrote.

use leptos::prelude::*;
use serde::Deserialize;

use super::groups;
use super::messages::{List, Marks, Me, Person, button, face, name_of, now, row};
use super::talk_rich::{self as rich, Meta, Names, Poll};
use super::{Answers, Drawn, Head, Said, drawn};
use crate::address::{Address, segment};
use crate::calc::html::esc;
use crate::calc::mentions;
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
    /// A group's message carries who wrote it, and how many replies stand under it.
    sender: Option<Sender>,
    reply_count: u32,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Sender {
    id: String,
    name: Option<String>,
    handle: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Member {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
    role: String,
}

impl Member {
    fn called(&self) -> &str {
        called(self.name.as_deref(), self.handle.as_deref())
    }
}

/// What a member goes by.
fn called<'a>(name: Option<&'a str>, handle: Option<&'a str>) -> &'a str {
    let given = |s: Option<&'a str>| s.filter(|s| !s.is_empty());
    given(name).or_else(|| given(handle)).unwrap_or_else(|| use_t("feed").s("member-fallback", "Member"))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GroupAnswer {
    group: Group,
    #[serde(default)]
    has_more: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Group {
    name: String,
    members: Vec<Member>,
    messages: Vec<Message>,
}

#[derive(Deserialize)]
struct Listed {
    groups: Vec<groups::Group>,
}

/// What a group has that a conversation of two does not.
struct Team {
    name: String,
    members: Vec<Member>,
    listed: Vec<groups::Group>,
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
    let id = Some(address.param("conversationId")).filter(|id| !id.is_empty()).unwrap_or_else(|| address.param("id"));
    if id.is_empty() { address.query("id").unwrap_or_default() } else { id }
}

fn in_group(address: &Address) -> bool {
    address.query("kind") == Some("group") || address.path.contains("/groups/")
}

/// Who is asking, the thread, the list beside it (and the other person), the chat's extras and the two switches.
/// `?older=` asks for an earlier page of the thread and `?side=1` for the list alone.
pub fn asks(address: &Address) -> Vec<String> {
    let id = segment(id_of(address));
    if in_group(address) {
        let older = address.query("older").map_or_else(String::new, |c| ["&before=", &segment(c)].concat());
        return vec![
            "/api/auth/get-session".into(),
            ["/api/group-chats/", &id, "?limit=50", &older].concat(),
            "/api/group-chats".into(),
            ["/api/chats/group/", &id, "/meta"].concat(),
        ];
    }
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

/// Words, with the members they name linked to their profiles.
fn mentioned(words: &str, team: &Team, viewer: &str) -> String {
    let handles: Vec<&str> = team.members.iter().map(|m| m.handle.as_deref().unwrap_or_default()).collect();
    let mut html = String::new();
    let mut from = 0;
    for (start, end, member) in mentions::found(words, &handles) {
        let member = &team.members[member];
        html += &[
            "",
            &esc(&words[from..start]),
            "<a class=\"talk-mention\" href=\"/u/",
            &esc(&segment(member.handle.as_deref().unwrap_or_default())),
            "\"",
            if member.id == viewer { " data-mention-me" } else { "" },
            ">",
            &esc(&words[start..end]),
            "</a>",
        ]
        .concat();
        from = end;
    }
    html + &esc(&words[from..])
}

fn body(m: &Message, author: &str, who: &Who) -> String {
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
    // A group's inline poll stands under the words of the message that carries it.
    let inline = who.team.is_some() && m.poll.is_some() && m.kind.as_deref().is_none_or(|k| k == "text");
    let card =
        m.kind.as_deref().filter(|_| !inline).and_then(|k| rich::card(k, m.meta.as_ref(), m.poll.as_ref(), author));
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
        let said = who.team.map_or_else(|| esc(&words).to_string(), |team| mentioned(&words, team, who.viewer));
        html += &["<p class=\"talk-words\" dir=\"auto\">", &said, "</p>"].concat();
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
    if inline && let Some(poll) = rich::card("poll", None, m.poll.as_ref(), author) {
        html += &poll;
    }
    html
}

struct Who<'a> {
    viewer: &'a str,
    other: &'a str,
    saved: bool,
    pinned: Vec<&'a str>,
    team: Option<&'a Team>,
}

impl<'a> Who<'a> {
    fn names(&self) -> Names<'a> {
        let members =
            self.team.map_or_else(Vec::new, |t| t.members.iter().map(|m| (m.id.as_str(), m.called())).collect());
        Names { viewer: self.viewer, other: self.other, members }
    }
}

/// One message. `last` is the viewer's newest, the one that may say Seen.
fn message(m: &Message, who: &Who, last: bool) -> String {
    let t = use_t("feed");
    let line = matches!(m.kind.as_deref(), Some("system" | "tip"));
    if line {
        let (icon, said) = rich::line(m.meta.as_ref(), &m.content, &who.names());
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
    let theirs = m.sender.as_ref().map_or(who.other, |s| called(s.name.as_deref(), s.handle.as_deref()));
    let name = if mine { t.s("you-label", "You") } else { theirs };
    let mut meta = ["<span class=\"sr-only\"><bdi>", &esc(name), "</bdi>, </span>", &time(&m.created_at)].concat();
    if m.edited_at.is_some() && !gone {
        meta += &["<span>", &esc(t.s("edited", "edited")), "</span>"].concat();
    }
    if mine && last && m.read && !who.saved && !gone {
        meta +=
            &["<span class=\"talk-seen\">", &markup(Icon::CheckCheck, "size-4"), &esc(t.s("seen", "Seen")), "</span>"]
                .concat();
    }
    // In a group, whose words these are is said over them.
    let from = if who.team.is_some() && !mine {
        ["<p class=\"talk-from\"><bdi>", &esc(name), "</bdi></p>"].concat()
    } else {
        String::new()
    };
    let replies = if m.reply_count == 0 {
        String::new()
    } else {
        let said = use_t("f-messaging").count(
            "thread-reply-count",
            "{{count}} reply",
            "{{count}} replies",
            m.reply_count as usize,
        );
        [
            "<button type=\"button\" class=\"talk-thread-open\" data-act=\"thread\">",
            &markup(Icon::MessageSquareText, "size-4"),
            "<span>",
            &esc(&said),
            "</span></button>",
        ]
        .concat()
    };
    let rest = [
        &from,
        "<div class=\"talk-slip\">",
        &body(m, name, who),
        "</div><button type=\"button\" class=\"talk-more\" data-act=\"more\" aria-haspopup=\"menu\" aria-label=\"",
        &esc(t.s("message-actions", "Message actions")),
        "\">",
        &markup(Icon::MoreHorizontal, "size-4"),
        "</button><p class=\"talk-meta\">",
        &meta,
        "</p>",
        &reactions(&m.reactions, who.viewer),
        &replies,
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
        "\"",
        // A mention's notification points here.
        &if who.team.is_some() { [" id=\"group-message-", &esc(&m.id), "\""].concat() } else { String::new() },
        " data-sig=\"",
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
    team: Option<Team>,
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
            team: self.team.as_ref(),
        }
    }
}

/// None when something was not answered: a page load then falls to React, and an open page keeps what it has.
fn open(address: &Address, answers: &Answers) -> Option<Open> {
    let Me { user } = answers.found(0)?;
    if in_group(address) {
        let GroupAnswer { group, has_more } = answers.found(1)?;
        let Listed { groups } = answers.found(2)?;
        let meta: Meta = answers.found(3)?;
        let mut messages = group.messages;
        for m in &mut messages {
            m.sender_id = m.sender.as_ref().map(|s| s.id.clone()).unwrap_or_default();
        }
        (!id_of(address).is_empty()).then_some(())?;
        return Some(Open {
            viewer: user?.id,
            thread: Thread { messages, other: None, has_more, request: None },
            list: List::default(),
            meta,
            pref: Pref::default(),
            team: Some(Team { name: group.name, members: group.members, listed: groups }),
        });
    }
    let thread: Thread = answers.found(1)?;
    let list: List = answers.found(2)?;
    let meta: Meta = answers.found(3)?;
    let pref: Pref = answers.found(4).unwrap_or_default();
    (!id_of(address).is_empty()).then_some(())?;
    Some(Open { viewer: user?.id, thread, list, meta, pref, team: None })
}

/// The thread was answered as not there: a stranger's, a wrong address, or a request still waiting for this reader.
fn missing(address: &Address, answers: &Answers) -> bool {
    if in_group(address) {
        matches!(answers.said::<GroupAnswer>(1), Some(Said::Missing))
    } else {
        matches!(answers.said::<Thread>(1), Some(Said::Missing))
    }
}

fn side(open: &Open, current: &str) -> String {
    let now = now();
    if let Some(team) = &open.team {
        return team.listed.iter().map(|g| groups::row(g, current, now)).collect();
    }
    let marks = Marks { viewer: open.viewer.clone(), scheduled: Default::default(), replied: Default::default() };
    let here = ["href=\"/messages/", &esc(&segment(current)), "\""].concat();
    let rows: String = open.list.conversations.iter().map(|c| row(c, &marks, now)).collect();
    rows.replace(&here, &[&here, " aria-current=\"page\""].concat())
}

fn head(open: &Open, other: &Person) -> String {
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
        "\" data-other=\"",
        if saved { "" } else { &other.id },
        "\"",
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

/// A group's head: its name opens who is in it.
fn group_head(open: &Open, id: &str, team: &Team) -> String {
    let t = use_t("feed");
    let role = if team.members.iter().any(|m| m.id == open.viewer && m.role == "admin") {
        [" \u{b7} ", &esc(use_t("group-admins").s("viewer-admin", "You are an admin"))].concat()
    } else {
        String::new()
    };
    [
        "<a class=\"talk-icon talk-back\" href=\"/messages?tab=groups\" aria-label=\"",
        &esc(t.s("back", "Back")),
        "\">",
        &markup(Icon::ArrowLeft, "size-5 rtl:-scale-x-100"),
        "</a><div class=\"talk-who\"><h1><button type=\"button\" class=\"talk-name\" data-act=\"info\" aria-haspopup=\"dialog\"><bdi>",
        &esc(&team.name),
        "</bdi></button></h1><p class=\"talk-state\">",
        &esc(&groups::members(team.members.len())),
        &role,
        "</p></div><a class=\"talk-icon\" href=\"/when?groupChatId=",
        &esc(&segment(id)),
        "\" aria-label=\"",
        &esc(use_t("f-calendar").s("find-a-time", "Find a time")),
        "\" title=\"",
        &esc(use_t("f-calendar").s("find-a-time", "Find a time")),
        "\">",
        &markup(Icon::CalendarCheck, "size-5"),
        "</a>",
        &icon_act("options", Icon::SlidersHorizontal, use_t("f-messaging").s("chat-options", "Chat options"), ""),
        &icon_act("leave", Icon::LogOut, t.s("leave-group", "Leave group"), ""),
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

fn composer(request: Option<&str>, group: Option<&str>) -> String {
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
            if group.is_none() {
                icon_act("voice", Icon::Mic, n.s("talk-voice", "Record a voice note"), "")
            } else {
                String::new()
            },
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
        &esc(&group.map_or_else(
            || t.s("type-a-message", "Type a message...").to_owned(),
            |name| t.s("message-placeholder", "Message {{name}}\u{2026}").replace("{{name}}", name),
        )),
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
        ("thread", use_t("f-messaging").s("thread-reply-action", "Reply in thread")),
        ("removed", use_t("group-chat-admin").s("removed-from-group", "You were removed from {{name}}")),
        ("leave-title", t.s("leave-group-confirm", "Leave this group?")),
        ("leave-do", t.s("leave-group", "Leave group")),
        ("leave-failed", use_t("notifications-inbox").s("group-leave-failed", "Could not leave the group")),
        ("members", use_t("group-mentions").s("picker-label", "Members to mention")),
        (
            "older-mention",
            use_t("group-mentions").s("message-older", "The message you opened is older than the messages shown here."),
        ),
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
        ("muted-forever", use_t("message-push").s("muted-forever", "Muted until you turn it back on")),
        ("muted-until", use_t("message-push").s("muted-until", "Muted until {{time}}")),
        ("local-time", use_t("f-profile-plus").s("local-time", "It's {{time}} for {{name}}")),
        ("group-call", use_t("c-groupcall").s("start", "Start a group call")),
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
    let team = open.team.as_ref();
    let other = if team.is_some() { None } else { Some(open.other(id)?) };
    let who = open.who(id);
    let older = older(&open.thread);
    let rows = rows(&open.thread, &who);
    let name = team.map_or_else(|| other.map_or("", name_of), |t| &t.name);
    let head = match (team, other) {
        (Some(team), _) => group_head(open, id, team),
        (None, other) => head(open, other?),
    };
    let about = match (team, other) {
        (Some(team), _) => members_of(team, &open.viewer),
        (None, other) => {
            let other = other?;
            [
                "\" data-other=\"",
                &esc(&other.id),
                "\" data-handle=\"",
                &esc(other.username.as_deref().unwrap_or_default()),
                "\" data-image=\"",
                &esc(other.image.as_deref().unwrap_or_default()),
                "\">",
            ]
            .concat()
        }
    };
    Some(
        [
            "<section class=\"talk-pane\" data-id=\"",
            &esc(id),
            "\" data-viewer=\"",
            &esc(&open.viewer),
            "\" data-name=\"",
            &esc(name),
            if team.is_some() { "\" data-kind=\"group\">" } else { "" },
            &about,
            "<header class=\"talk-head\">",
            &head,
            "</header>",
            &rich::extras(&open.meta, &open.viewer, who.other),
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
            &composer(open.thread.request.as_deref(), team.map(|t| t.name.as_str())),
            "</div></section>",
        ]
        .concat(),
    )
}

/// Who an `@` can offer: everyone in the group but the reader.
fn members_of(team: &Team, viewer: &str) -> String {
    let rows: String = team
        .members
        .iter()
        .filter(|m| m.id != viewer)
        .filter_map(|m| {
            let handle = m.handle.as_deref().filter(|h| !h.is_empty())?;
            Some(
                [
                    "<li data-handle=\"",
                    &esc(handle),
                    "\" data-name=\"",
                    &esc(m.called()),
                    "\">",
                    &face(m.image.as_deref(), 32),
                    "</li>",
                ]
                .concat(),
            )
        })
        .collect();
    ["<template class=\"talk-members\"><ul>", &rows, "</ul></template>"].concat()
}

/// What stands in the pane when there is no conversation to show.
fn not_found(group: bool) -> String {
    let t = use_t("feed");
    if group {
        return [
            "<section class=\"talk-pane talk-pane--none\"><h1>",
            &esc(t.s("group-not-found", "Group not found")),
            "</h1><a class=\"talk-link\" href=\"/messages?tab=groups\">",
            &esc(t.s("back-to-groups", "Back to groups")),
            "</a></section>",
        ]
        .concat();
    }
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
    let group = in_group(address);
    let words_of = use_t("notifications-inbox");
    let title =
        if group { words_of.s("group-talk-title", "Group chat") } else { words_of.s("talk-title", "Conversation") };
    let about = if group {
        words_of.s("group-talk-description", "A group chat on RMH Studios.")
    } else {
        words_of.s("talk-description", "A private conversation on RMH Studios.")
    };
    if answers.0.len() <= 1 {
        return if group {
            groups::for_a_visitor(address, title, about)
        } else {
            super::messages::for_a_visitor(address, title, about)
        };
    }
    let id = id_of(address);
    let (pane, side, words) = if missing(address, answers) {
        (not_found(group), String::new(), String::new())
    } else {
        let found = open(address, answers)?;
        (pane(&found, id)?, side(&found, id), words())
    };
    let inbox =
        if group { use_t("feed").s("inbox-tab-groups", "Groups") } else { use_t("feed").s("inbox-title", "Inbox") };
    let html = [
        "<nav class=\"talk-side\" aria-label=\"",
        &esc(inbox),
        "\"><a class=\"talk-side__all\" href=\"",
        if group { "/messages?tab=groups" } else { "/messages" },
        "\">",
        &markup(if group { Icon::Users } else { Icon::Inbox }, "size-5"),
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
/// another conversation's whole pane (`&pane=1`). `&kind=group` is a group's.
pub fn part(address: &Address, answers: &Answers) -> Option<Drawn> {
    let id = id_of(address);
    let html = if missing(address, answers) {
        "<div data-missing></div>".to_owned()
    } else {
        let found = open(address, answers)?;
        if address.query("side").is_some() {
            ["<ul>", &side(&found, id), "</ul>"].concat()
        } else if address.query("pane").is_some() {
            pane(&found, id)?
        } else {
            let who = found.who(id);
            let other = who.other;
            [
                "<ol data-older=\"",
                &esc(older(&found.thread)),
                "\">",
                &rows(&found.thread, &who),
                "</ol>",
                &rich::extras(&found.meta, &found.viewer, other),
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
        let who = Who { viewer: "me", other: "Ada", saved: false, pinned: Vec::new(), team: None };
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
    fn a_groups_message_says_who_wrote_it_and_links_who_it_names() {
        let owner = Owner::new();
        owner.set();
        provide_context(crate::i18n::Locale::ENGLISH);
        let member =
            |id: &str, handle: &str| Member { id: id.into(), handle: Some(handle.into()), ..Member::default() };
        let team =
            Team { name: "Crew".into(), members: vec![member("me", "mo"), member("u2", "ada")], listed: Vec::new() };
        let who = Who { viewer: "me", other: "", saved: false, pinned: Vec::new(), team: Some(&team) };
        let m = Message {
            id: "m1".into(),
            sender_id: "u2".into(),
            sender: Some(Sender { id: "u2".into(), name: Some("<Ada>".into()), handle: None }),
            content: "@mo <b> @nobody".into(),
            created_at: "2026-01-01T10:00:00.000Z".into(),
            ..Message::default()
        };
        let html = message(&m, &who, false);
        assert!(html.contains("<p class=\"talk-from\"><bdi>&lt;Ada&gt;</bdi></p>"));
        assert!(html.contains("href=\"/u/mo\" data-mention-me>@mo</a> &lt;b&gt; @nobody"));
    }
}
