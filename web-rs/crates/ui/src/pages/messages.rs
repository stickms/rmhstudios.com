//! /messages, the Messages tab of the Inbox: a sorting cabinet, one pigeonhole a conversation. What is new is a sealed
//! letter in the page's colour. Every row is drawn here, from the list's own answer: a message the app would not show
//! (hidden, unsent, a request not accepted) is never in it. A conversation itself is React's.

use std::collections::HashSet;

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, Head, drawn};
use crate::address::{Address, segment};
use crate::calc::html::esc;
use crate::dates::{Day, Moment};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::layout::{Waiting, early};
use crate::ui::button::{Size, Variant};

/// `MAX_FOLDERS`, `FOLDER_NAME_MAX` (`lib/chat-plus/types.ts`), `AWAY_BODY_MAX` (`lib/messages/away.ts`).
const FOLDERS: usize = 10;
const FOLDER_NAME: &str = "40";
const AWAY_BODY: &str = "300";

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub(super) struct List {
    pub(super) conversations: Vec<Conversation>,
    #[serde(default)]
    next_cursor: Option<String>,
    #[serde(default)]
    has_more: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Conversation {
    pub(super) id: String,
    pub(super) other_user: Person,
    last_message: Option<Message>,
    unread_count: u32,
    last_message_at: String,
    #[serde(default)]
    match_snippet: Option<String>,
    #[serde(default)]
    pinned: bool,
    #[serde(default)]
    muted: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Person {
    pub(super) id: String,
    pub(super) name: Option<String>,
    pub(super) image: Option<String>,
    #[serde(default)]
    pub(super) username: Option<String>,
    #[serde(default)]
    pub(super) is_bot: bool,
    /// What a search of people calls it when there is no username.
    #[serde(default)]
    handle: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Message {
    content: String,
    sender_id: String,
    created_at: String,
    #[serde(default)]
    gif_url: Option<String>,
    #[serde(default)]
    image_urls: Option<Vec<String>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Away {
    away: Option<OwnAway>,
    #[serde(default)]
    auto_replied_chat_ids: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct OwnAway {
    body: String,
    start_day: String,
    end_day: String,
    tz: String,
    show_on_profile: bool,
    active: bool,
}

#[derive(Deserialize)]
struct Scheduled {
    messages: Vec<ScheduledRow>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ScheduledRow {
    chat_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sidebar {
    request_count: usize,
}

#[derive(Deserialize)]
struct SavedAnswer {
    saved: Option<Saved>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    conversation_id: String,
    preview: String,
    preview_kind: String,
}

#[derive(Deserialize)]
pub(super) struct Folders {
    pub(super) folders: Vec<Folder>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Folder {
    id: String,
    name: String,
    scope_keys: Vec<String>,
}

#[derive(Deserialize)]
struct People {
    users: Vec<Person>,
}

#[derive(Deserialize)]
pub(super) struct Me {
    pub(super) user: Option<Session>,
}

#[derive(Deserialize)]
pub(super) struct Session {
    pub(super) id: String,
}

/// The view an address asks for: `all`, `unread` or a folder's id.
pub(super) fn view_of(address: &Address) -> &str {
    if address.query("filter") == Some("unread") {
        "unread"
    } else {
        address.query("folder").filter(|f| !f.is_empty()).unwrap_or("all")
    }
}

fn list_path(address: &Address) -> String {
    let mut path = String::from("/api/messages?");
    if address.query("filter") == Some("unread") {
        path += "filter=unread";
    } else if let Some(folder) = address.query("folder").filter(|f| !f.is_empty()) {
        path += "folder=";
        path += &segment(folder);
    }
    if let Some(cursor) = address.query("cursor") {
        path += "&cursor=";
        path += &segment(cursor);
    }
    path
}

/// The list and the marks on its rows, then what stands round the first page of it. Who is asking comes first.
pub fn asks(address: &Address) -> Vec<String> {
    if super::groups::tab(address) {
        return super::groups::asks(address);
    }
    if let Some(q) = address.query("q") {
        return vec!["/api/auth/get-session".into(), format!("/api/messages/search?q={}", segment(q))];
    }
    if let Some(q) = address.query("people") {
        return vec![format!("/api/users/search?q={}", segment(q))];
    }
    let mut asks = vec![
        "/api/auth/get-session".into(),
        list_path(address),
        "/api/messages/away".into(),
        "/api/messages/scheduled".into(),
    ];
    if address.query("cursor").is_none() {
        asks.extend(["/api/messages/sidebar".into(), "/api/messages/saved".into(), "/api/chat-folders".into()]);
    }
    asks
}

pub(super) fn now() -> Moment {
    Moment::from_ms(
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64),
    )
}

/// `formatTime` of the list: now, minutes, hours, days, then the date.
pub(super) fn when(at: &str, now: Moment) -> String {
    let t = use_t("feed");
    let Some(then) = Moment::read(at) else { return String::new() };
    let minutes = (now.ms() - then.ms()).max(0) / 60_000;
    let (hours, days) = (minutes / 60, minutes / 1440);
    let short = if minutes < 1 {
        t.s("time-now", "now").to_owned()
    } else if minutes < 60 {
        t.count("time-minutes", "{{count}}m", "{{count}}m", minutes as usize).into_owned()
    } else if hours < 24 {
        t.count("time-hours", "{{count}}h", "{{count}}h", hours as usize).into_owned()
    } else if days < 7 {
        t.count("time-days", "{{count}}d", "{{count}}d", days as usize).into_owned()
    } else {
        // The browser writes it again with the reader's own day (`browser/messages.rs`).
        return [
            "<time class=\"mail-when\" data-day datetime=\"",
            &esc(at),
            "\">",
            &esc(&then.day(Day::Short)),
            "</time>",
        ]
        .concat();
    };
    ["<time class=\"mail-when\" datetime=\"", &esc(at), "\">", &esc(&short), "</time>"].concat()
}

pub(super) fn face(image: Option<&str>, size: u32) -> String {
    crate::avatar::html(image, "", size, "mail-face")
}

fn glyph(icon: Icon) -> String {
    ["<span class=\"mail-face mail-face--mark\">", &markup(icon, "size-6"), "</span>"].concat()
}

pub(super) fn name_of(person: &Person) -> &str {
    person.name.as_deref().filter(|n| !n.is_empty()).unwrap_or_else(|| use_t("feed").s("unknown-user", "Unknown"))
}

fn handle(person: &Person) -> String {
    person
        .username
        .as_deref()
        .or(person.handle.as_deref())
        .filter(|h| !h.is_empty())
        .map_or_else(String::new, |h| ["<span class=\"mail-handle\" dir=\"ltr\">@", &esc(h), "</span>"].concat())
}

fn mark(icon: Icon, label: &str) -> String {
    [
        "<span class=\"mail-mark\" role=\"img\" aria-label=\"",
        &esc(label),
        "\" title=\"",
        &esc(label),
        "\">",
        &markup(icon, "size-4"),
        "</span>",
    ]
    .concat()
}

pub(super) struct Marks {
    pub(super) viewer: String,
    pub(super) scheduled: HashSet<String>,
    pub(super) replied: HashSet<String>,
}

pub(super) fn row(c: &Conversation, marks: &Marks, now: Moment) -> String {
    let t = use_t("feed");
    let pins = use_t("pinned-conversations");
    let person = &c.other_user;
    let last = c.last_message.as_ref();
    let snippet = c.match_snippet.as_deref().filter(|s| !s.trim().is_empty());
    let said = snippet.or_else(|| last.map(|m| m.content.as_str()).filter(|s| !s.trim().is_empty()));
    let preview = match (said, last) {
        (Some(said), _) => {
            let yours = snippet.is_none() && last.is_some_and(|m| m.sender_id == marks.viewer);
            let you = if yours { [&esc(t.s("you-prefix", "You:")), " "].concat() } else { String::new() };
            [you, "<bdi>".into(), esc(said).to_string(), "</bdi>".into()].concat()
        }
        (None, Some(m)) if m.gif_url.is_some() => esc(t.s("sent-a-gif", "GIF")).to_string(),
        (None, Some(m)) if m.image_urls.as_ref().is_some_and(|i| !i.is_empty()) => {
            esc(t.s("sent-a-photo", "Photo")).to_string()
        }
        _ => String::new(),
    };
    let own = person.id == marks.viewer;
    let name = if own {
        esc(use_t("f-messaging").s("saved-messages", "Saved Messages")).to_string()
    } else {
        ["<bdi>", &esc(name_of(person)), "</bdi>"].concat()
    };
    let unread = c.unread_count;
    let mut tail = String::new();
    if c.pinned {
        tail += &mark(Icon::Pin, pins.s("pinned", "Pinned"));
    }
    if c.muted {
        tail += &["<span class=\"mail-said\">", &esc(pins.s("muted", "Muted")), "</span>"].concat();
    }
    if marks.scheduled.contains(&c.id) {
        tail += &mark(Icon::Clock, use_t("send-later").s("inbox-clock-label", "Has scheduled messages"));
    }
    if marks.replied.contains(&c.id) {
        tail +=
            &["<span class=\"mail-said\">", &esc(use_t("away-message").s("auto-replied", "Auto-replied")), "</span>"]
                .concat();
    }
    if let Some(last) = last {
        tail += &when(&last.created_at, now);
    }
    let stamp = if unread == 0 {
        String::new()
    } else {
        let shown = if unread > 99 { "99+".to_owned() } else { unread.to_string() };
        [
            "<span class=\"mail-stamp\"><span>",
            &shown,
            "</span><span class=\"sr-only\"> ",
            &esc(use_t("notifications-inbox").s("unread-sr", "Unread")),
            "</span></span>",
        ]
        .concat()
    };
    [
        "<li class=\"mail-hole\" data-id=\"",
        &esc(&c.id),
        "\" data-at=\"",
        &esc(&c.last_message_at),
        "\" data-unread=\"",
        &unread.to_string(),
        "\"",
        if c.pinned { " data-pinned" } else { "" },
        "><a class=\"mail-letter\" href=\"/messages/",
        &esc(&segment(&c.id)),
        "\">",
        &face(person.image.as_deref(), 56),
        "<span class=\"mail-text\"><span class=\"mail-top\"><span class=\"mail-name\">",
        &name,
        "</span>",
        &if own { String::new() } else { handle(person) },
        &if person.is_bot {
            mark(Icon::Bot, use_t("f-devplatform").s("automated-hint", "Automated account"))
        } else {
            String::new()
        },
        "</span><span class=\"mail-preview\" dir=\"auto\">",
        &preview,
        "</span><span class=\"mail-tail\">",
        &tail,
        "</span></span>",
        &stamp,
        "</a></li>",
    ]
    .concat()
}

/// A row that is not a conversation of the list: Requests, Saved Messages. `open` is its link or button.
fn desk_row(open: &str, close: &str, icon: Icon, name: &str, about: &str) -> String {
    [
        "<li class=\"mail-hole mail-hole--desk\">",
        open,
        &glyph(icon),
        "<span class=\"mail-text\"><span class=\"mail-top\"><span class=\"mail-name\">",
        &esc(name),
        "</span></span><span class=\"mail-preview\" dir=\"auto\">",
        &esc(about),
        "</span></span>",
        close,
        "</li>",
    ]
    .concat()
}

fn desk_rows(answers: &Answers) -> String {
    let mut rows = String::new();
    if let Some(Sidebar { request_count: count }) = answers.found(4)
        && count > 0
    {
        let t = use_t("message-requests");
        rows += &desk_row(
            "<a class=\"mail-letter\" href=\"/messages/requests\">",
            "</a>",
            Icon::Inbox,
            &t.count("entry-title", "Requests ({{count}})", "Requests ({{count}})", count),
            t.s("entry-hint", "First messages from people who cannot message you directly"),
        );
    }
    if let Some(SavedAnswer { saved }) = answers.found(5) {
        let t = use_t("f-messaging");
        let about = match saved.as_ref() {
            Some(s) if !s.preview.is_empty() => s.preview.as_str(),
            Some(s) if s.preview_kind == "image" => t.s("saved-preview-photo", "Photo"),
            Some(s) if s.preview_kind == "gif" => t.s("saved-preview-gif", "GIF"),
            Some(s) if s.preview_kind == "voice" => t.s("saved-preview-voice", "Voice note"),
            _ => t.s("saved-empty", "Notes, links and media just for you"),
        };
        let (open, close) = match &saved {
            Some(s) => (
                ["<a class=\"mail-letter\" href=\"/messages/", &esc(&segment(&s.conversation_id)), "\">"].concat(),
                "</a>",
            ),
            None => ("<button type=\"button\" class=\"mail-letter\" data-act=\"saved\">".to_owned(), "</button>"),
        };
        rows += &desk_row(&open, close, Icon::Bookmark, t.s("saved-messages", "Saved Messages"), about);
    }
    rows
}

/// A kit button, as a string.
pub(super) fn button(variant: Variant, act: &str, icon: Option<Icon>, label: &str, extra: &str) -> String {
    [
        "<button type=\"button\" data-slot=\"button\" data-variant=\"",
        if matches!(variant, Variant::Primary) { "primary" } else { "default" },
        "\" class=\"",
        variant.class(Size::Default),
        "\" data-act=\"",
        act,
        "\" ",
        extra,
        ">",
        &icon.map_or_else(String::new, |i| markup(i, "size-4")),
        "<span class=\"mail-word\">",
        &esc(label),
        "</span></button>",
    ]
    .concat()
}

/// What changes with the list: the chips, the away line, the cabinet and the folders' dialog.
struct Sorted {
    unread: u32,
    chips: String,
    away: String,
    rows: String,
    end: String,
}

/// All and Unread, and the member's own folders.
pub(super) fn chips(folders: &[Folder], shown: &str) -> String {
    let words = use_t("f-messaging");
    let mut chips = String::new();
    let mut chip = |id: &str, label: &str| {
        chips += &[
            "<button type=\"button\" class=\"mail-chip\" data-folder=\"",
            &esc(id),
            "\" aria-pressed=\"",
            if id == shown { "true" } else { "false" },
            "\"><bdi>",
            &esc(label),
            "</bdi></button>",
        ]
        .concat();
    };
    if !folders.is_empty() {
        chip("all", words.s("folder-all", "All"));
    }
    chip("unread", words.s("folder-unread", "Unread"));
    for folder in folders {
        chip(&folder.id, &folder.name);
    }
    chips
}

fn sorted(address: &Address, answers: &Answers) -> Option<(Sorted, Vec<Folder>, Option<OwnAway>)> {
    let Me { user } = answers.found(0)?;
    let list: List = answers.found(1)?;
    let away: Option<Away> = answers.found(2);
    let scheduled: Option<Scheduled> = answers.found(3);
    let folders = answers.found::<Folders>(6).map(|f| f.folders).unwrap_or_default();
    let (away, replied) = away.map_or((None, Vec::new()), |a| (a.away, a.auto_replied_chat_ids));
    let marks = Marks {
        viewer: user?.id,
        scheduled: scheduled.map(|s| s.messages.into_iter().map(|m| m.chat_id).collect()).unwrap_or_default(),
        replied: replied.into_iter().collect(),
    };
    let t = use_t("feed");
    let shown = view_of(address);
    let now = now();
    let unread = list.conversations.iter().map(|c| c.unread_count).sum();
    let chips = chips(&folders, shown);
    let away_words = use_t("away-message");
    let line = away.as_ref().map_or_else(String::new, |a| {
        let day =
            Moment::read(&[&a.end_day, "T00:00:00Z"].concat()).map_or_else(|| a.end_day.clone(), |m| m.day(Day::Short));
        let said = if a.active {
            away_words.with("inbox-on-until", "Away message on until {{date}}", &[("date", &day)])
        } else {
            away_words.with("inbox-starts", "Away message set, ends {{date}}", &[("date", &day)])
        };
        [
            "<span class=\"mail-away__said\">",
            &markup(Icon::Moon, "size-4"),
            &esc(&said),
            "</span>",
            &button(Variant::Default, "away", Some(Icon::Pencil), away_words.s("edit", "Edit"), ""),
            &button(Variant::Default, "away-off", Some(Icon::X), away_words.s("turn-off", "Turn off"), ""),
        ]
        .concat()
    });
    let mut rows = String::new();
    if shown == "all" && address.query("cursor").is_none() {
        rows += &desk_rows(answers);
    }
    let empty = list.conversations.is_empty() && address.query("cursor").is_none();
    for conversation in &list.conversations {
        rows += &row(conversation, &marks, now);
    }
    if empty {
        let none = esc(t.s("no-messages-yet", "No messages yet"));
        rows += &if shown == "all" {
            [
                "<li class=\"mail-note\" data-slot=\"empty-state\"><p class=\"t-heading\">",
                &none,
                "</p><p>",
                &esc(t.s("no-messages-hint", "Start a new chat, or message someone from their profile page.")),
                "</p>",
                &button(Variant::Primary, "new", None, t.s("new-chat", "New chat"), ""),
                "</li>",
            ]
            .concat()
        } else {
            ["<li class=\"mail-note\"><p>", &none, "</p></li>"].concat()
        };
    }
    let end = match list.next_cursor.filter(|c| list.has_more && !c.is_empty()) {
        Some(next) => button(
            Variant::Default,
            "more",
            None,
            t.s("load-more", "Load more"),
            &["data-next=\"", &esc(&next), "\""].concat(),
        ),
        None if !empty => ["<p>", &esc(t.s("no-more-conversations", "No more conversations")), "</p>"].concat(),
        None => String::new(),
    };
    Some((Sorted { unread, chips, away: line, rows, end }, folders, away))
}

pub(super) fn folder_dialog(folders: &[Folder]) -> String {
    let t = use_t("f-messaging");
    let rows: String = folders
        .iter()
        .map(|f| {
            let count = f.scope_keys.len();
            [
                "<li class=\"mail-folder\" data-id=\"",
                &esc(&f.id),
                "\"><input class=\"surface-field min-h-11 min-w-0 flex-1 rounded-site px-3 text-sm text-site-text\" aria-label=\"",
                &esc(t.s("folder-rename-label", "Folder name")),
                "\" maxlength=\"",
                FOLDER_NAME,
                "\" data-was=\"",
                &esc(&f.name),
                "\" value=\"",
                &esc(&f.name),
                "\"><span class=\"mail-count\">",
                &esc(&t.count("folder-chat-count", "{{count}} chat", "{{count}} chats", count)),
                "</span>",
                &button(Variant::Default, "folder-save", Some(Icon::Check), t.s("folder-save", "Save name"), "hidden"),
                &button(
                    Variant::Default,
                    "folder-delete",
                    Some(Icon::Trash2),
                    &t.with("folder-delete", "Delete {{name}}", &[("name", &f.name)]),
                    "",
                ),
                "</li>",
            ]
            .concat()
        })
        .collect();
    let none = if folders.is_empty() {
        ["<li class=\"mail-count\">", &esc(t.s("folders-none", "No folders yet.")), "</li>"].concat()
    } else {
        String::new()
    };
    let create = if folders.len() < FOLDERS {
        [
            "<form class=\"mail-form__row\" data-form=\"folder\"><input class=\"surface-field min-h-11 min-w-0 flex-1 rounded-site px-3 text-sm text-site-text\" aria-label=\"",
            &esc(t.s("folder-new-label", "New folder name")),
            "\" placeholder=\"",
            &esc(t.s("folder-new-placeholder", "New folder, e.g. Friends")),
            "\" maxlength=\"",
            FOLDER_NAME,
            "\">",
            &submit(t.s("folder-create", "Create")),
            "</form>",
        ]
        .concat()
    } else {
        String::new()
    };
    [
        title(
            t.s("folders-manage", "Manage folders"),
            t.s(
                "folders-manage-help",
                "Add a chat to a folder from its Chat options. Deleting a folder never deletes the chats in it.",
            ),
        )
        .as_str(),
        "<ul class=\"mail-folders\">",
        &rows,
        &none,
        "</ul>",
        &create,
    ]
    .concat()
}

fn title(title: &str, about: &str) -> String {
    [
        "<div class=\"flex flex-col gap-2 pe-11 text-start\"><h2 data-dialog-title class=\"t-heading\">",
        &esc(title),
        "</h2><p data-dialog-description class=\"text-sm text-site-text-muted\">",
        &esc(about),
        "</p></div>",
    ]
    .concat()
}

pub(super) fn submit(label: &str) -> String {
    [
        "<button type=\"submit\" data-slot=\"button\" data-variant=\"primary\" class=\"",
        Variant::Primary.class(Size::Default),
        "\">",
        &esc(label),
        "</button>",
    ]
    .concat()
}

fn away_dialog(away: Option<&OwnAway>) -> String {
    let t = use_t("away-message");
    let field = "surface-field min-h-11 w-full rounded-site px-3 py-2 text-sm text-site-text";
    let body = away.map_or("", |a| &a.body);
    let tz = away.map_or("", |a| &a.tz);
    [
        title(
            t.s("dialog-title", "Away message"),
            t.s("dialog-description", "People in your accepted conversations get this once while you are away. Group chats and message requests are not answered."),
        ).as_str(),
        "<form class=\"mail-form\" data-form=\"away\" data-tz=\"",
        &esc(tz),
        "\" data-start=\"",
        &esc(away.map_or("", |a| &a.start_day)),
        "\" data-end=\"",
        &esc(away.map_or("", |a| &a.end_day)),
        "\"><label class=\"t-label\">",
        &esc(t.s("body-label", "Message")),
        "<textarea name=\"body\" rows=\"4\" dir=\"auto\" maxlength=\"",
        AWAY_BODY,
        "\" class=\"",
        field,
        "\">",
        &esc(body),
        "</textarea></label><p class=\"mail-count\" data-length></p><div class=\"mail-form__days\"><label class=\"t-label\"><span data-from=\"",
        &esc(t.s("start-label", "From (optional, {{tz}})")),
        "\"></span><input type=\"date\" name=\"startDay\" class=\"",
        field,
        "\"></label><label class=\"t-label\"><span data-until=\"",
        &esc(t.s("end-label", "Until ({{tz}})")),
        "\"></span><input type=\"date\" name=\"endDay\" required class=\"",
        field,
        "\"></label></div><label class=\"mail-check\"><input type=\"checkbox\" name=\"showOnProfile\"",
        if away.is_some_and(|a| a.show_on_profile) { " checked" } else { "" },
        "><span>",
        &esc(t.s("profile-label", "Also show \"Away until \u{2026}\" on my profile")),
        "</span></label><p class=\"mail-error\" role=\"alert\"></p><div class=\"mail-form__row mail-form__end\">",
        &button(Variant::Default, "close", None, t.s("cancel", "Cancel"), ""),
        &submit(t.s("save", "Save")),
        "</div></form>",
    ]
    .concat()
}

fn new_dialog() -> String {
    let t = use_t("feed");
    [
        "<h2 data-dialog-title class=\"t-heading pe-11\">",
        &esc(t.s("new-chat-title", "Start a new chat")),
        "</h2><input type=\"search\" data-people-search dir=\"auto\" autocomplete=\"off\" class=\"surface-field min-h-11 w-full rounded-site-sm px-3 text-sm text-site-text\" aria-label=\"",
        &esc(t.s("field-search-people", "Search people")),
        "\" placeholder=\"",
        &esc(t.s("search-people-placeholder", "Search people\u{2026}")),
        "\"><div class=\"mail-people\" aria-live=\"polite\"><p>",
        &esc(t.s("type-to-search-people", "Type a name to search.")),
        "</p></div>",
    ]
    .concat()
}

/// The words the behaviour needs that only the server can pick.
fn said() -> String {
    let t = use_t("feed");
    let away = use_t("away-message");
    let folders = use_t("f-messaging");
    [
        ("data-type", t.s("type-to-search-people", "Type a name to search.")),
        ("data-searching", t.s("searching", "Searching...")),
        ("data-start-failed", t.s("could-not-start-chat", "Could not start chat")),
        ("data-saved-failed", folders.s("saved-open-failed", "Could not open Saved Messages")),
        ("data-folder-failed", folders.s("folder-failed", "Could not update the folder")),
        ("data-off-failed", away.s("turn-off-failed", "Could not turn off your away message")),
        ("data-away-saved", away.s("saved", "Away message saved")),
        ("data-too-far", away.s("error-too-far", "Choose an end date within {{days}} days.")),
        ("data-dates", away.s("error-dates", "The end date must be today or later, and not before the start.")),
        ("data-away-failed", away.s("error-generic", "Could not save your away message. Try again.")),
        ("data-load-failed", use_t("notifications-inbox").s("messages-load-failed", "Could not load your messages.")),
        ("data-retry", use_t("notifications-inbox").s("retry", "Try again")),
    ]
    .iter()
    .map(|(name, value)| [" ", name, "=\"", &esc(value), "\""].concat())
    .collect()
}

/// The list's share of a part: what the browser swaps in.
fn part_html(sorted: &Sorted, folders: &str, away: &str) -> String {
    [
        "<div class=\"mail-part\" data-unread=\"",
        &sorted.unread.to_string(),
        "\"><div class=\"mail-chips\">",
        &sorted.chips,
        "</div><div class=\"mail-away\">",
        &sorted.away,
        "</div><ul class=\"mail-rows\">",
        &sorted.rows,
        "</ul><div class=\"mail-end\">",
        &sorted.end,
        "</div><template class=\"mail-t-folders\">",
        folders,
        "</template><template class=\"mail-t-away\">",
        away,
        "</template></div>",
    ]
    .concat()
}

/// A change of view, the next page, a search, or people to write to.
pub fn part(address: &Address, answers: &Answers) -> Option<Drawn> {
    if super::groups::tab(address) {
        return super::groups::part(address, answers);
    }
    let t = use_t("feed");
    if address.query("people").is_some() {
        let People { users } = answers.found(0)?;
        let rows: String = users
            .iter()
            .map(|u| {
                [
                    "<li><button type=\"button\" class=\"mail-person\" data-person=\"",
                    &esc(&u.id),
                    "\">",
                    &face(u.image.as_deref(), 40),
                    "<span class=\"mail-text\"><bdi class=\"mail-name\">",
                    &esc(name_of(u)),
                    "</bdi>",
                    &handle(u),
                    "</span></button></li>",
                ]
                .concat()
            })
            .collect();
        let html = if rows.is_empty() {
            ["<p>", &esc(t.s("no-people-found", "No people found.")), "</p>"].concat()
        } else {
            ["<ul>", &rows, "</ul>"].concat()
        };
        return drawn(view! { <div class="mail-part" inner_html=html></div> });
    }
    if address.query("q").is_some() {
        let Me { user } = answers.found(0)?;
        let list: List = answers.found(1)?;
        let marks = Marks { viewer: user?.id, scheduled: HashSet::new(), replied: HashSet::new() };
        let now = now();
        let rows: String = list.conversations.iter().map(|c| row(c, &marks, now)).collect();
        let html = if rows.is_empty() {
            [
                "<p class=\"mail-note\">",
                &esc(t.s("no-search-results", "No people or messages match your search.")),
                "</p>",
            ]
            .concat()
        } else {
            ["<ul class=\"mail-rows\">", &rows, "</ul>"].concat()
        };
        return drawn(view! { <div class="mail-part" inner_html=html></div> });
    }
    let (sorted, folders, away) = sorted(address, answers)?;
    let html = part_html(&sorted, &folder_dialog(&folders), &away_dialog(away.as_ref()));
    drawn(view! { <div class="mail-got" inner_html=html></div> })
}

/// What a visitor finds in place of messages.
pub(super) fn signed_out() -> impl IntoView {
    let t = use_t("feed");
    view! {
        <div class="mail-note mail-note--out" data-slot="empty-state">
            <p class="t-heading">{t.s("sign-in-to-view-messages", "Sign in to view messages")}</p>
            <a data-slot="button" data-variant="primary" class=Variant::Primary.class(Size::Default) href="/login">
                {t.s("sign-in", "Sign in")}
            </a>
        </div>
    }
}

/// A page of a member's own messages (requests, a conversation) for a visitor, under the page's own title.
pub(super) fn for_a_visitor(address: &Address, title: &str, description: &str) -> Option<Drawn> {
    let view = view! {
        <div data-slot="site-main-column" class="tape-page mail-page w-full min-w-0 pb-dock">
            {super::inbox::sign("messages")}
            {signed_out()}
        </div>
    };
    Some(drawn(view)?.with_head(Head {
        title: format!("{title} | RMH Studios"),
        description: description.to_owned(),
        path: address.path.to_string(),
        hidden: true,
        ..Head::default()
    }))
}

pub fn page(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("feed");
    let waiting = early();
    // A member's answers are the list's and the build's words; a visitor has the words alone.
    let member = answers.0.len() > 1;
    let title_word = t.s("inbox-title", "Inbox");
    let body = if waiting {
        view! { <Waiting count=6 class="mail-waits" height="5.5rem" /> }.into_any()
    } else if member {
        let (sorted, folders, away) = sorted(address, answers)?;
        let html = desk(&sorted, &folder_dialog(&folders), &away_dialog(away.as_ref()));
        view! { <div class="mail-desk" inner_html=html></div> }.into_any()
    } else {
        signed_out().into_any()
    };
    let view = view! {
        <div data-slot="site-main-column" class="tape-page mail-page w-full min-w-0 pb-dock">
            <span hidden data-shell-margin="off" data-shell-wide></span>
            {super::inbox::sign("messages")}
            {body}
        </div>
    };
    Some(
        drawn(view)?.with_head(Head {
            title: format!("{title_word} | RMH Studios"),
            description: use_t("notifications-inbox")
                .s("messages-description", "Your direct messages and group chats on RMH Studios.")
                .to_owned(),
            path: address.path.to_string(),
            ..Head::default()
        }),
    )
}

/// The counter (postmark, search, views, acts) over the cabinet.
fn desk(sorted: &Sorted, folders: &str, away_form: &str) -> String {
    let t = use_t("feed");
    let n = use_t("notifications-inbox");
    let more = use_t("f-messaging");
    let none = if sorted.unread == 0 { " data-none" } else { "" };
    let acts = [
        button(Variant::Primary, "new", Some(Icon::SquarePen), t.s("new-chat", "New chat"), ""),
        button(
            Variant::Default,
            "read-all",
            Some(Icon::CheckCheck),
            t.s("mark-all-as-read", "Mark all as read"),
            if sorted.unread == 0 { "disabled" } else { "" },
        ),
        button(
            Variant::Default,
            "away",
            Some(Icon::Moon),
            use_t("away-message").s("set-away-message", "Set an away message"),
            if sorted.away.is_empty() { "data-away-set" } else { "data-away-set hidden" },
        ),
        button(Variant::Default, "folders", Some(Icon::FolderCog), more.s("folders-manage", "Manage folders"), ""),
    ]
    .concat();
    [
        "<div class=\"mail-counter\"><p class=\"mail-post\"",
        none,
        "><span class=\"mail-post__count\">",
        &sorted.unread.to_string(),
        "</span><span class=\"mail-post__word\">",
        &esc(n.s("tape-new", "new")),
        "</span></p><input type=\"search\" class=\"mail-search surface-field min-h-11 rounded-site px-3 text-sm text-site-text\" dir=\"auto\" autocomplete=\"off\" aria-label=\"",
        &esc(t.s("search-messages", "Search messages")),
        "\" placeholder=\"",
        &esc(t.s("search-chats-placeholder", "Search chats\u{2026}")),
        "\"><div class=\"mail-chips\" role=\"group\" aria-label=\"",
        &esc(more.s("folder-tabs", "Chat folders")),
        "\">",
        &sorted.chips,
        "</div><div class=\"mail-acts\">",
        &acts,
        "</div></div><div class=\"mail-away\">",
        &sorted.away,
        "</div><p class=\"sr-only mail-status\" role=\"status\"></p><div class=\"mail-body\"><ul class=\"mail-rows\">",
        &sorted.rows,
        "</ul><div class=\"mail-end\">",
        &sorted.end,
        "</div></div><div class=\"mail-found\" hidden></div><template class=\"mail-t-folders\">",
        folders,
        "</template><template class=\"mail-t-away\">",
        away_form,
        "</template><template class=\"mail-t-new\">",
        &new_dialog(),
        "</template><template class=\"mail-t-words\"><span",
        &said(),
        "></span></template>",
    ]
    .concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn address(query: &'static str) -> Address {
        Address::matched("/api/rs/messages", "/api/rs/messages", Some(query)).expect("the part's own address")
    }

    #[test]
    fn a_view_asks_for_its_own_list() {
        assert_eq!(list_path(&address("filter=unread")), "/api/messages?filter=unread");
        assert_eq!(list_path(&address("folder=a%2Fb&cursor=c1")), "/api/messages?folder=a%2Fb&cursor=c1");
        assert_eq!(view_of(&address("folder=f1")), "f1");
        // A later page asks for nothing that stands round the first.
        assert_eq!(asks(&address("cursor=c1")).len(), 4);
        assert_eq!(asks(&address("filter=unread")).len(), 7);
    }
}
