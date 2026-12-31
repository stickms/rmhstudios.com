//! The chat (`ChatPanel`, `ChatMediaEmbed`, `SlowModeBar`, the GIF and emoji pickers and `:shortcodes:`).

use std::collections::BTreeMap;

use kit::{Answer, Cx, Html, html, json, number, use_t};
use serde::{Deserialize, Serialize};

use super::super::bridge::call;
use super::super::icons::icon;
use super::super::{Msg as App, Stage, encode};
use super::{CHAT_REACTIONS, Field, Msg, Nothing, RoomUi, Sheet, TYPING_DEBOUNCE_MS, act, app, later};
use crate::engine::text::{self, duration};
use crate::engine::types::{Message, Mode, Room, System};

const MAX_LENGTH: usize = 300;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Gif {
    pub id: String,
    pub url: String,
    pub preview: String,
    pub description: String,
}

#[derive(Default)]
pub struct Gifs {
    pub query: String,
    pub results: Vec<Gif>,
    pub next: Option<String>,
    pub loading: bool,
    /// `unavailable` or `failed`.
    pub error: Option<&'static str>,
    asked: u32,
}

/// A category of the emoji picker: what to insert, what to show (a character, or a picture's address) and its name.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Category {
    pub id: String,
    pub label: String,
    pub items: Vec<(String, String, String)>,
}

#[derive(Default)]
pub struct Emoji {
    pub query: String,
    pub categories: Vec<Category>,
}

#[derive(Default)]
pub struct State {
    pub draft: String,
    reply_to: Option<String>,
    attach: bool,
    /// Where the composer's caret is, in UTF-16 units.
    pub caret: usize,
    mention: Option<String>,
    suggestions: Vec<(String, String)>,
    active: usize,
    pub gifs: Option<Gifs>,
    pub emoji: Option<Emoji>,
    /// The message a right press opened the menu of, and where.
    pub menu: Option<(String, f64, f64)>,
    /// The message whose reactions are offered.
    pub picker: Option<String>,
    pub scrolled_up: bool,
    typed_at: f64,
    images: BTreeMap<String, Image>,
}

#[derive(Clone, Debug, Default)]
struct Image {
    failed: bool,
    /// A Tenor share's own picture.
    src: Option<String>,
}

impl State {
    /// `id|x|y` of a right press.
    pub fn context(&mut self, at: &str) {
        let mut parts = at.split('|');
        if let (Some(id), Some(x), Some(y)) = (parts.next(), parts.next(), parts.next()) {
            self.menu = Some((id.into(), x.parse().unwrap_or(0.0), y.parse().unwrap_or(0.0)));
        }
    }

    pub fn suggesting(&self) -> bool {
        !self.suggestions.is_empty()
    }
}

#[derive(Serialize, Deserialize)]
pub enum Act {
    Send,
    Reply(String),
    CancelReply,
    React(String, String),
    Picker(String),
    Pin(Option<String>),
    Report(String),
    Latest,
    Attach,
    Mention(String),
    Suggest(usize),
    /// The arrows, Enter, Tab and Escape while suggestions are offered.
    Move(i32),
    Take,
    Dismiss,
    Gifs,
    GifSearch(u32),
    #[serde(skip)]
    GifsFound(Box<(u32, bool, Answer)>),
    MoreGifs,
    TakeGif(String),
    Emoji,
    TakeEmoji(String),
    Seek(f64),
    SlowMode(String),
    ImageFailed(String),
    #[serde(skip)]
    Resolved(Box<(String, Answer)>),
}

fn c(act_: Act) -> Msg {
    Msg::Chat(act_)
}

fn on(act_: Act) -> String {
    act(c(act_))
}

fn search(ui: &mut RoomUi, cx: &mut Cx<App>, more: bool) {
    let Some(gifs) = &mut ui.chat.gifs else { return };
    gifs.loading = true;
    let pos = if more { gifs.next.clone() } else { None };
    if !more {
        gifs.error = None;
    }
    let mut params = Vec::new();
    if !gifs.query.trim().is_empty() {
        params.push(["q=", &encode(gifs.query.trim())].concat());
    }
    if let Some(pos) = pos {
        params.push(["pos=", &encode(&pos)].concat());
    }
    let query = if params.is_empty() { String::new() } else { ["?", &params.join("&")].concat() };
    let asked = gifs.asked;
    cx.get(&["/api/gif/search", &query].concat(), move |a| app(c(Act::GifsFound(Box::new((asked, more, a))))));
}

fn emoji(ui: &mut RoomUi) {
    if let Some(picker) = &mut ui.chat.emoji {
        picker.categories = json::read(&call("emoji", &[&picker.query])).unwrap_or_default();
    }
}

pub fn field(ui: &mut RoomUi, cx: &mut Cx<App>, field: Field, value: String) {
    match field {
        Field::Chat => {
            let chat = &mut ui.chat;
            chat.caret = call("caret", &["#tube-compose"]).parse().unwrap_or_else(|_| value.encode_utf16().count());
            // `:name:` turns into its emoji as the last colon is typed.
            #[derive(Deserialize)]
            struct Changed {
                next: Option<String>,
                caret: usize,
                #[serde(default)]
                suggestions: Vec<(String, String)>,
            }
            let changed = json::read::<Changed>(&call("shortcodes", &[&value, &chat.caret.to_string()]));
            let mut value: String = value.chars().take(MAX_LENGTH).collect();
            chat.active = 0;
            chat.suggestions = Vec::new();
            if let Some(changed) = changed {
                if let Some(next) = changed.next {
                    value = next;
                    chat.caret = changed.caret;
                    call("set_caret", &["#tube-compose", &changed.caret.to_string()]);
                }
                chat.suggestions = changed.suggestions;
            }
            chat.mention = text::typing_mention(&value, chat.caret);
            chat.draft = value;
            if cx.clock - chat.typed_at >= TYPING_DEBOUNCE_MS {
                chat.typed_at = cx.clock;
                cx.emit("rmhtube:chat:typing", &Nothing {});
            }
        }
        Field::GifQuery => {
            if let Some(gifs) = &mut ui.chat.gifs {
                gifs.query = value;
                gifs.asked += 1;
                later(cx, 300.0, c(Act::GifSearch(gifs.asked)));
            }
        }
        Field::EmojiQuery => {
            if let Some(picker) = &mut ui.chat.emoji {
                picker.query = value;
            }
            emoji(ui);
        }
        _ => {}
    }
}

/// Puts `text` where the caret is.
fn insert(ui: &mut RoomUi, text: &str) {
    let chat = &mut ui.chat;
    let caret = call("caret", &["#tube-compose"]).parse().unwrap_or(chat.caret);
    let before = text::before(&chat.draft, caret).len();
    chat.draft.insert_str(before, text);
    chat.caret = caret + text.encode_utf16().count();
    call("set_caret", &["#tube-compose", &chat.caret.to_string()]);
}

fn take(ui: &mut RoomUi, at: usize) {
    let chat = &mut ui.chat;
    let Some((_, emoji)) = chat.suggestions.get(at).cloned() else { return };
    let before = text::before(&chat.draft, chat.caret);
    let Some(start) = before.rfind(':') else { return };
    let units = before[..start].encode_utf16().count() + emoji.encode_utf16().count() + 1;
    chat.draft = [&chat.draft[..start], &emoji, " ", &chat.draft[before.len()..]].concat();
    chat.caret = units;
    chat.suggestions = Vec::new();
    call("set_caret", &["#tube-compose", &units.to_string()]);
}

fn send(ui: &mut RoomUi, cx: &mut Cx<App>) {
    let now = ui.server_now(cx.clock);
    let Some(room) = &ui.room else { return };
    let chat = &mut ui.chat;
    let content = chat.draft.trim().to_owned();
    if content.is_empty() || chat_locked(ui.slow.blocked_until, cx.clock) > 0 {
        return;
    }
    let mentions: Vec<&str> = text::mentions(&content)
        .iter()
        .filter(|(_, is)| *is)
        .filter_map(|(word, _)| room.members.iter().find(|m| m.user_name == word[1..]).map(|m| m.user_id.as_str()))
        .collect();
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Say<'a> {
        content: &'a str,
        #[serde(skip_serializing_if = "Option::is_none")]
        reply_to_id: Option<&'a str>,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        mentions: Vec<&'a str>,
        #[serde(skip_serializing_if = "Option::is_none")]
        timestamp: Option<f64>,
    }
    // A reply never names a message that is gone.
    let reply_to_id = chat.reply_to.as_deref().filter(|id| room.chat.iter().any(|m| m.id == *id));
    let timestamp = (chat.attach && room.video_state.mode == Mode::Vod)
        .then(|| crate::engine::sync::extrapolate(&room.video_state, now).floor().max(0.0));
    cx.emit("rmhtube:room:chat", &Say { content: &content, reply_to_id, mentions, timestamp });
    chat.draft.clear();
    chat.suggestions.clear();
    chat.reply_to = None;
    chat.attach = false;
    chat.mention = None;
    call("to_bottom", &[]);
}

/// Seconds the composer is still locked for.
fn chat_locked(until: f64, now: f64) -> u32 {
    if until > now { ((until - now) / 1000.0).ceil() as u32 } else { 0 }
}

pub fn update(ui: &mut RoomUi, cx: &mut Cx<App>, what: Act) {
    match what {
        Act::Send => send(ui, cx),
        Act::Reply(id) => {
            ui.chat.reply_to = Some(id);
            ui.chat.menu = None;
            cx.focus("#tube-compose");
        }
        Act::CancelReply => ui.chat.reply_to = None,
        Act::React(message_id, emoji) => {
            #[derive(Serialize)]
            #[serde(rename_all = "camelCase")]
            struct React<'a> {
                message_id: &'a str,
                emoji: &'a str,
            }
            cx.emit("rmhtube:chat:react", &React { message_id: &message_id, emoji: &emoji });
            ui.chat.picker = None;
        }
        Act::Picker(id) => ui.chat.picker = (ui.chat.picker.as_ref() != Some(&id)).then_some(id),
        Act::Pin(message_id) => {
            #[derive(Serialize)]
            #[serde(rename_all = "camelCase")]
            struct Pin<'a> {
                message_id: Option<&'a str>,
            }
            cx.emit("rmhtube:chat:pin", &Pin { message_id: message_id.as_deref() });
            ui.chat.menu = None;
        }
        Act::Report(id) => {
            ui.sheet = Some(Sheet::Report {
                kind: "tube-chat",
                id,
                reason: String::new(),
                details: String::new(),
                sending: false,
            });
        }
        Act::Latest => {
            ui.chat.scrolled_up = false;
            call("to_bottom", &["smooth"]);
        }
        Act::Attach => ui.chat.attach = !ui.chat.attach,
        Act::Mention(name) => {
            let chat = &mut ui.chat;
            let before = text::before(&chat.draft, chat.caret);
            if let Some(at) = before.rfind('@') {
                let inserted = format!("@{name} ");
                let units = before[..at].encode_utf16().count() + inserted.encode_utf16().count();
                chat.draft = [&chat.draft[..at], &inserted, &chat.draft[before.len()..]].concat();
                chat.caret = units;
                call("set_caret", &["#tube-compose", &units.to_string()]);
            }
            chat.mention = None;
        }
        Act::Suggest(at) => take(ui, at),
        Act::Move(by) => {
            let chat = &mut ui.chat;
            let len = chat.suggestions.len() as i32;
            if len > 0 {
                chat.active = (chat.active as i32 + by).rem_euclid(len) as usize;
            }
        }
        Act::Take => take(ui, ui.chat.active),
        Act::Dismiss => ui.chat.suggestions = Vec::new(),
        Act::Gifs => {
            if ui.chat.gifs.take().is_none() {
                ui.chat.gifs = Some(Gifs::default());
                search(ui, cx, false);
                cx.focus("#tube-gif-query");
            }
        }
        Act::GifSearch(asked) => {
            if ui.chat.gifs.as_ref().is_some_and(|g| g.asked == asked) {
                search(ui, cx, false);
            }
        }
        Act::MoreGifs => search(ui, cx, true),
        Act::GifsFound(found) => {
            let (asked, more, answer) = *found;
            #[derive(Deserialize)]
            struct Page {
                results: Vec<Gif>,
                next: Option<String>,
            }
            let Some(gifs) = ui.chat.gifs.as_mut().filter(|g| g.asked == asked) else { return };
            gifs.loading = false;
            if answer.status == 503 {
                gifs.error = Some("unavailable");
                gifs.results.clear();
                gifs.next = None;
            } else if let Some(page) = answer.found::<Page>() {
                if !more {
                    gifs.results.clear();
                }
                gifs.results.extend(page.results);
                gifs.next = page.next;
            } else {
                gifs.error = Some("failed");
            }
        }
        Act::TakeGif(url) => {
            let draft = &mut ui.chat.draft;
            if !draft.is_empty() {
                draft.push(' ');
            }
            draft.push_str(&url);
            ui.chat.gifs = None;
            cx.focus("#tube-compose");
        }
        Act::Emoji => {
            if ui.chat.emoji.take().is_none() {
                ui.chat.emoji = Some(Emoji::default());
                emoji(ui);
            }
        }
        Act::TakeEmoji(key) => {
            call("emoji_used", &[&key]);
            insert(ui, &key);
            ui.chat.emoji = None;
        }
        Act::Seek(time) => ui.emit_seek(cx, time),
        Act::SlowMode(seconds) => {
            #[derive(Serialize)]
            struct Set {
                seconds: f64,
            }
            if let Ok(seconds) = seconds.parse() {
                cx.emit("safety:slowmode:tube:set", &Set { seconds });
            }
        }
        Act::ImageFailed(url) => ui.chat.images.entry(url).or_default().failed = true,
        Act::Resolved(found) => {
            #[derive(Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct Gif {
                gif_url: String,
            }
            let (url, answer) = *found;
            let image = ui.chat.images.entry(url).or_default();
            match answer.found::<Gif>() {
                Some(gif) => image.src = Some(gif.gif_url),
                None => image.failed = true,
            }
        }
    }
}

/// Asks the site for the pictures of the Tenor shares in the chat.
pub fn unresolved(ui: &mut RoomUi, cx: &mut Cx<App>) {
    let Some(room) = &ui.room else { return };
    let shares: Vec<String> = room
        .chat
        .iter()
        .flat_map(|m| text::embeds(&m.content))
        .filter(|e| e.direct.is_none() && !ui.chat.images.contains_key(&e.original))
        .map(|e| e.original)
        .collect();
    for url in shares {
        let path = ["/api/oembed?url=", &encode(&url)].concat();
        ui.chat.images.insert(url.clone(), Image::default());
        cx.get(&path, move |a| app(c(Act::Resolved(Box::new((url, a))))));
    }
}

fn since(at: f64, now: f64) -> String {
    super::super::dates::since(at, now)
}

fn embeds(ui: &RoomUi, content: &str) -> Html {
    let t = use_t("c-rmhtube");
    let found = text::embeds(content);
    html! {
        @if !found.is_empty() {
            div class="flex flex-wrap gap-1.5 pl-3" {
                @for embed in &found {
                    @let image = ui.chat.images.get(&embed.original);
                    @let src = embed.direct.clone().or_else(|| image.and_then(|i| i.src.clone()));
                    @if image.is_some_and(|i| i.failed) {
                        div class="mt-1 inline-flex items-center gap-1.5 px-2 py-1 rounded-app-sm bg-app-surface text-app-text-dim text-xs" {
                            (icon("image-off", "h-3.5 w-3.5"))
                            (t.s("failed-to-load-media", "Failed to load media"))
                        }
                    } @else {
                        // The page's side gives the box the picture's own shape, and says when it would not load.
                        div class="mt-1 overflow-hidden rounded-app-sm app-glass" style="width:200px;height:150px" data-picture=(embed.original) {
                            @if let Some(src) = src {
                                a href=(embed.original) target="_blank" rel="noopener noreferrer" class="block h-full w-full" {
                                    img src=(src) alt="" loading="lazy" decoding="async" class="h-full w-full object-cover";
                                }
                            } @else {
                                div class="h-full w-full app-skeleton" {}
                            }
                        }
                    }
                }
            }
        }
    }
}

fn row(ui: &RoomUi, app_: &Stage, room: &Room, msg: &Message, now: f64) -> Html {
    let t = use_t("c-rmhtube");
    let reports = use_t("tube-chat-reports");
    let pinned = room.pinned_message.as_ref().is_some_and(|p| p.id == msg.id);
    let found = text::embeds(&msg.content);
    let words = text::without(&msg.content, &found);
    let names: Vec<&str> = msg
        .mentions
        .iter()
        .filter_map(|id| room.members.iter().find(|m| m.user_id == *id).map(|m| m.user_name.as_str()))
        .collect();
    let at = msg.timestamp;
    let report = reports.s("report-message", "Report message");
    let button = "p-1 rounded-app-sm hover:bg-app-surface transition-colors";
    html! {
        div data-key=(msg.id) class="group relative rounded-app-sm px-2 py-1 transition-colors hover:bg-app-surface" data-context=[room.is_host().then_some(&msg.id)] {
            @if msg.reply_to_removed && msg.reply_to_user_name.is_none() {
                div class="flex items-center gap-1 mb-0.5 pl-3" {
                    (icon("reply", "h-3 w-3 text-app-text-dim rotate-180"))
                    span class="text-xs text-app-text-dim" { (reports.s("message-removed", "Message removed")) }
                }
            }
            @if let (Some(_), Some(name)) = (&msg.reply_to_id, &msg.reply_to_user_name) {
                div class="flex items-center gap-1 mb-0.5 pl-3" {
                    (icon("reply", "h-3 w-3 text-app-text-dim rotate-180"))
                    span class="text-xs text-app-text-dim truncate max-w-50" {
                        span class="font-semibold" { (name) } ": " (msg.reply_to_content.as_deref().unwrap_or(""))
                    }
                }
            }
            div class="flex items-baseline gap-1.5 text-sm" {
                @if pinned { (icon("pin", "h-3 w-3 shrink-0 text-app-accent self-center")) }
                span class={ "font-semibold shrink-0 " (if msg.user_id == room.host_user_id { "text-app-accent" } else { "text-app-info" }) } { (msg.user_name) }
                @if !words.is_empty() {
                    span dir="auto" class="text-app-text wrap-break-word min-w-0" {
                        @for (piece, mention) in text::mentions(&words) {
                            @if mention && names.contains(&&piece[1..]) {
                                span class="font-bold text-app-accent" { (piece) }
                            } @else {
                                (piece)
                            }
                        }
                    }
                }
                @if let Some(at) = at {
                    @if room.is_leader() {
                        button type="button" data-do=(on(Act::Seek(at))) class="shrink-0 text-xs font-mono font-semibold text-app-accent underline underline-offset-2 hover:no-underline"
                            title=(t.with("jump-to", "Jump to {{time}}", &[("time", &duration(Some(at)))])) { (duration(Some(at))) }
                    } @else {
                        span class="shrink-0 text-xs font-mono font-semibold text-app-accent" { (duration(Some(at))) }
                    }
                }
                @if app_.own.show_timestamps {
                    span class="shrink-0 text-xs text-app-text-dim ml-auto" { (since(msg.created_at, now)) }
                }
            }
            (embeds(ui, &msg.content))
            @if !msg.reactions.is_empty() {
                div class="flex flex-wrap gap-1 mt-1 pl-3" {
                    @for (emoji, users) in &msg.reactions {
                        @let mine = users.contains(&room.my_user_id);
                        button type="button" data-do=(on(Act::React(msg.id.clone(), emoji.clone()))) aria-pressed=(mine.to_string())
                            class={ "inline-flex items-center gap-1 rounded-full surface-card px-1.5 py-0.5 text-xs transition-colors " (if mine { "border-app-accent bg-app-accent/10 text-app-accent" } else { "text-app-text-muted hover:border-app-text-muted" }) } {
                            span { (emoji) } span class="font-medium" { (number(users.len() as f64)) }
                        }
                    }
                }
            }
            // Shown to a pointer over the row, and to the keyboard in it.
            div class="absolute -top-2 right-1 flex items-center gap-0.5 rounded-app-sm border border-app-border bg-app-bg shadow-app-sm z-10 opacity-0 pointer-events-none group-hover:opacity-100 group-hover:pointer-events-auto group-focus-within:opacity-100 group-focus-within:pointer-events-auto" {
                button type="button" data-do=(on(Act::Reply(msg.id.clone()))) class=(button) title=(t.s("reply", "Reply")) aria-label=(t.s("reply", "Reply")) {
                    (icon("reply", "h-3.5 w-3.5 text-app-text-muted"))
                }
                button type="button" data-do=(on(Act::Picker(msg.id.clone()))) class=(button) title=(t.s("react", "React")) aria-label=(t.s("react", "React")) {
                    (icon("smile-plus", "h-3.5 w-3.5 text-app-text-muted"))
                }
                @if msg.user_id != room.my_user_id {
                    button type="button" data-do=(on(Act::Report(msg.id.clone()))) class=(button) title=(report) aria-label=(report) {
                        (icon("flag", "h-3.5 w-3.5 text-app-text-muted"))
                    }
                }
            }
            @if ui.chat.picker.as_ref() == Some(&msg.id) {
                div data-menu="react" class="absolute -top-8 right-1 flex items-center gap-0.5 rounded-app-sm border border-app-border bg-app-bg shadow-app px-1 py-0.5 z-20" {
                    @for emoji in CHAT_REACTIONS {
                        button type="button" data-do=(on(Act::React(msg.id.clone(), emoji.to_owned()))) class="p-1 rounded-app-sm hover:bg-app-surface transition-colors text-sm" title=(emoji) { (emoji) }
                    }
                }
            }
        }
    }
}

fn notice(app_: &Stage, line: &System, now: f64) -> Html {
    html! {
        div data-key=(line.id) class="text-center py-1" {
            span class="text-xs italic text-app-text-dim" {
                @if let Some(queued) = &line.playlist_queued {
                    (use_t("rmhtube-playlists")
                        .count("chat-playlist-queued", "{{name}} queued {{count}} video from {{playlist}}", "{{name}} queued {{count}} videos from {{playlist}}", i64::from(queued.count))
                        .replace("{{name}}", &queued.user_name)
                        .replace("{{playlist}}", &queued.playlist_name))
                } @else {
                    (line.content)
                }
                @if app_.own.show_timestamps { span class="ml-2 opacity-60" { (since(line.created_at, now)) } }
            }
        }
    }
}

enum Entry<'a> {
    Said(&'a Message),
    Happened(&'a System),
}

fn transcript(ui: &RoomUi, app_: &Stage, room: &Room, now: f64) -> Html {
    let t = use_t("c-rmhtube");
    let mut entries: Vec<(f64, Entry)> = room.chat.iter().map(|m| (m.created_at, Entry::Said(m))).collect();
    entries.extend(ui.system.iter().map(|s| (s.created_at, Entry::Happened(s))));
    entries.sort_by(|a, b| a.0.total_cmp(&b.0));
    html! {
        div data-key="transcript" class="relative flex-1 min-h-0" {
            div class="h-full overflow-y-auto px-1.5 py-3" data-stick {
                div class="space-y-1.5" role="log" {
                    @if entries.is_empty() {
                        p class="text-xs text-center py-4 text-app-text-dim" { (t.s("no-messages-yet", "No messages yet")) }
                    }
                    @for (_, entry) in &entries {
                        @match entry {
                            Entry::Said(msg) => (row(ui, app_, room, msg, now)),
                            Entry::Happened(line) => @if app_.own.show_system_messages { (notice(app_, line, now)) },
                        }
                    }
                }
            }
            @if ui.chat.scrolled_up && !entries.is_empty() {
                button type="button" data-do=(on(Act::Latest))
                    class="absolute bottom-2 left-1/2 -translate-x-1/2 flex items-center gap-1.5 rounded-full surface-card px-3 py-1 text-xs font-medium text-app-text transition-colors hover:bg-app-surface-hover" {
                    (icon("arrow-down", "h-3 w-3"))
                    (t.s("jump-to-latest", "Jump to latest"))
                }
            }
        }
    }
}

fn typing(room: &Room) -> Option<String> {
    let t = use_t("c-rmhtube");
    let names: Vec<&str> = room
        .typing_users
        .iter()
        .filter(|id| **id != room.my_user_id)
        .filter_map(|id| room.members.iter().find(|m| m.user_id == *id).map(|m| m.user_name.as_str()))
        .collect();
    let text = match names[..] {
        [] => return None,
        [name] => t.with("typing-one", "{{name}} is typing…", &[("name", &name)]),
        [a, b] => t.with("typing-two", "{{a}} and {{b}} are typing…", &[("a", &a), ("b", &b)]),
        [a, b, ..] => t.with("typing-many", "{{a}}, {{b}} and others are typing…", &[("a", &a), ("b", &b)]),
    };
    Some(text.into_owned())
}

fn slow_bar(ui: &RoomUi, room: &Room, now: f64) -> Html {
    let t = use_t("f-safety");
    let slow = ui.slow;
    let left = chat_locked(slow.blocked_until, now);
    let cooldown = (slow.cooldown_ms / 1000.0).round();
    let active = cooldown > 0.0 || slow.auto_engaged;
    if !active && !room.is_host() && left == 0 && !slow.new_account {
        return html! {};
    }
    let text = if slow.new_account && left == 0 {
        t.s("slow-new-account", "Chat is paused for brand-new accounts while the room is busy.").into()
    } else if left > 0 {
        t.with("slow-wait", "Slow mode: wait {{seconds}}s to send again", &[("seconds", &left)])
    } else if active {
        let seconds = cooldown.max(if slow.auto_engaged { 10.0 } else { 0.0 });
        t.with("slow-active", "Slow mode is on ({{seconds}}s between messages)", &[("seconds", &seconds)])
    } else {
        t.s("slow-off", "Slow mode is off").into()
    };
    html! {
        div data-key="slow" class="flex items-center gap-2 px-2 py-1 text-xs text-app-text-dim" role="status" aria-live="polite" {
            (icon("timer", "h-3.5 w-3.5 shrink-0"))
            span class="min-w-0 flex-1 truncate" { (text) }
            @if room.is_host() {
                select aria-label=(t.s("slow-set-label", "Slow mode cooldown")) data-change=(on(Act::SlowMode("$value".into()))) data-value=(cooldown)
                    class="h-8 min-w-20 w-auto rounded-app-sm border border-app-border bg-app-bg px-2 text-xs text-app-text pointer-coarse:h-11" {
                    @for s in [0_u32, 5, 10, 30, 60, 300] {
                        option value=(s) selected[f64::from(s) == cooldown] {
                            @if s == 0 { (t.s("slow-choice-off", "Off")) }
                            @else if s >= 60 { (t.with("slow-choice-min", "{{minutes}} min", &[("minutes", &(s / 60))])) }
                            @else { (t.with("slow-choice-sec", "{{seconds}}s", &[("seconds", &s)])) }
                        }
                    }
                }
            }
        }
    }
}

fn gif_picker(gifs: &Gifs) -> Html {
    let t = use_t("feed");
    if gifs.error == Some("unavailable") {
        return html! {};
    }
    html! {
        div data-key="gifs" class="px-1.5 pb-2" {
            div class="p-4" {
                div class="flex items-center justify-between gap-2 mb-2" {
                    div class="relative flex-1" {
                        (icon("search", "absolute start-3 top-1/2 -translate-y-1/2 w-4 h-4 text-site-text-muted"))
                        input id="tube-gif-query" aria-label=(t.s("field-search-gifs", "Search GIFs")) value=(gifs.query)
                            data-input=(act(Msg::Field(Field::GifQuery, "$value".into()))) placeholder=(t.s("gif-search-placeholder", "Search GIFs..."))
                            class="w-full surface-field text-site-text placeholder:text-site-text-muted text-sm rounded-site-sm ps-9 pe-3 py-2 outline-none focus:border-site-accent transition-colors";
                    }
                    button type="button" data-do=(on(Act::Gifs)) aria-label=(t.s("close", "Close")) class="inline-flex size-9 items-center justify-center rounded-full text-site-text-muted hover:bg-site-bg-subtle pointer-coarse:size-11" {
                        (icon("x", "h-4 w-4"))
                    }
                }
                div class="max-h-72 overflow-y-auto" {
                    @if gifs.error == Some("failed") {
                        div class="flex items-center justify-center gap-2 py-6 text-site-text-muted text-xs" {
                            (icon("image-off", "w-4 h-4")) (t.s("gif-search-failed", "Could not load GIFs. Try again."))
                        }
                    }
                    @if gifs.error.is_none() && gifs.results.is_empty() && !gifs.loading {
                        div class="py-6 text-center text-xs text-site-text-muted" { (t.s("gif-search-empty", "No GIFs found")) }
                    }
                    div class="grid grid-cols-2 gap-1" {
                        @for g in &gifs.results {
                            button data-key=(g.id) type="button" data-do=(on(Act::TakeGif(g.url.clone())))
                                class="block rounded-site-sm overflow-hidden border border-site-border hover:border-site-accent transition-colors" {
                                img src=(g.preview) alt=(if g.description.is_empty() { t.s("gif-alt", "GIF") } else { &g.description }) loading="lazy" class="w-full h-auto";
                            }
                        }
                    }
                    @if gifs.loading {
                        div class="grid grid-cols-2 gap-1 mt-1" { div class="h-24 rounded-site-sm bg-site-bg-subtle" {} div class="h-24 rounded-site-sm bg-site-bg-subtle" {} }
                    }
                    // The page's side presses this as it comes into view.
                    @if gifs.next.is_some() && !gifs.loading {
                        button data-key="more" type="button" data-do=(on(Act::MoreGifs)) data-sentinel class="h-2 w-full" aria-hidden="true" tabindex="-1" {}
                    }
                }
                div class="pt-1.5 text-micro text-site-text-muted text-end" { (t.s("powered-by-klipy", "Powered by KLIPY")) }
            }
        }
    }
}

fn emoji_panel(picker: &Emoji) -> Html {
    let t = use_t("feed");
    html! {
        div data-menu="emoji" class="surface-overlay absolute bottom-full right-0 z-50 mb-1 flex h-[360px] w-[300px] max-w-[calc(100vw-1.5rem)] flex-col rounded-site p-2" {
            input type="text" value=(picker.query) data-input=(act(Msg::Field(Field::EmojiQuery, "$value".into()))) placeholder=(t.s("emoji-search", "Search emoji"))
                aria-label=(t.s("emoji-search", "Search emoji")) class="surface-field mb-2 w-full rounded-site-sm px-3 py-1.5 text-sm text-site-text outline-none";
            div class="min-h-0 flex-1 overflow-y-auto" data-no-twemoji {
                @for category in &picker.categories {
                    div data-key=(category.id) {
                        p class="py-1 text-xs font-semibold text-site-text-muted" { (t.of(&["emoji-cat-", &category.id].concat(), &category.label)) }
                        div class="grid grid-cols-8 gap-0.5" {
                            @for (key, shown, name) in &category.items {
                                button type="button" data-do=(on(Act::TakeEmoji(key.clone()))) title=(name) aria-label=(name)
                                    class="flex aspect-square items-center justify-center rounded-site-sm text-xl hover:bg-site-bg-subtle pointer-coarse:min-h-8" {
                                    @if shown.starts_with('/') || shown.starts_with("http") { img src=(shown) alt=(name) class="size-6 object-contain" loading="lazy"; } @else { (shown) }
                                }
                            }
                        }
                    }
                }
                @if picker.categories.is_empty() {
                    p class="py-6 text-center text-xs text-site-text-muted" { (t.s("emoji-none", "No emoji found")) }
                }
            }
        }
    }
}

pub fn view(ui: &RoomUi, app_: &Stage, room: &Room) -> Html {
    let t = use_t("c-rmhtube");
    let now = app_.clock;
    let chat = &ui.chat;
    let reply = chat.reply_to.as_ref().and_then(|id| room.chat.iter().find(|m| m.id == *id));
    let members: Vec<_> = chat.mention.as_ref().map_or_else(Vec::new, |filter| {
        room.members
            .iter()
            .filter(|m| m.user_id != room.my_user_id && m.user_name.to_lowercase().contains(filter))
            .collect()
    });
    let placeholder = reply.map_or_else(
        || t.s("type-a-message", "Type a message...").into(),
        |m| t.with("reply-to-placeholder", "Reply to {{userName}}...", &[("userName", &m.user_name)]),
    );
    let locked = chat_locked(ui.slow.blocked_until, now) > 0;
    let icon_button = "shrink-0 rounded-app-sm px-2 py-2 text-app-text-dim hover:text-app-accent transition-colors";
    html! {
        div class="flex flex-col h-full" {
            div class="px-3 py-2 border-b border-app-border" { h3 class="text-sm font-semibold text-app-text-muted" { (t.s("chat", "Chat")) } }
            @if let Some(pinned) = &room.pinned_message {
                div data-key="pinned" class="flex items-start gap-2 px-3 py-2 border-b border-app-border bg-app-surface" {
                    (icon("pin", "h-3.5 w-3.5 shrink-0 mt-0.5 text-app-accent"))
                    div class="flex-1 min-w-0" {
                        p class="text-xs font-semibold text-app-accent" { (t.with("pinned-by", "Pinned by {{userName}}", &[("userName", &pinned.user_name)])) }
                        p class="text-xs text-app-text truncate" { (pinned.content) }
                    }
                    @if room.is_host() {
                        button type="button" data-do=(on(Act::Pin(None))) class="shrink-0 p-0.5 rounded-app-sm hover:bg-app-border transition-colors"
                            title=(t.s("unpin-message", "Unpin message")) aria-label=(t.s("unpin-message", "Unpin message")) { (icon("x", "h-3.5 w-3.5 text-app-text-muted")) }
                    }
                }
            }
            (transcript(ui, app_, room, now))
            @if let Some(text) = typing(room) {
                div data-key="typing" class="px-3 py-1 border-t border-app-border" { p class="text-xs italic text-app-text-dim" { (text) } }
            }
            @if let Some(reply) = reply {
                div data-key="reply" class="flex items-center gap-2 px-3 py-1.5 border-t border-app-border bg-app-surface" {
                    (icon("reply", "h-3.5 w-3.5 shrink-0 text-app-accent rotate-180"))
                    div class="flex-1 min-w-0" {
                        span class="text-xs font-semibold text-app-accent" { (reply.user_name) }
                        p class="text-xs text-app-text-muted truncate" { (reply.content) }
                    }
                    button type="button" data-do=(on(Act::CancelReply)) class="shrink-0 p-0.5 rounded-app-sm hover:bg-app-border transition-colors"
                        aria-label=(t.s("cancel-reply", "Cancel reply")) { (icon("x", "h-3.5 w-3.5 text-app-text-muted")) }
                }
            }
            @if !members.is_empty() {
                div data-key="mentions" data-motion="pop" data-state="open" class="relative mx-3 mb-1 origin-bottom rounded-app-sm border border-app-border bg-app-bg shadow-app overflow-hidden max-h-32 overflow-y-auto" {
                    @for member in members {
                        button type="button" data-do=(on(Act::Mention(member.user_name.clone()))) class="flex items-center gap-2 w-full px-3 py-1.5 text-left text-sm hover:bg-app-surface transition-colors" {
                            (icon("at-sign", "h-3.5 w-3.5 text-app-text-dim"))
                            span class="text-app-text" { (member.user_name) }
                        }
                    }
                }
            }
            @if let Some(gifs) = &chat.gifs { (gif_picker(gifs)) }
            (slow_bar(ui, room, now))
            form data-key="composer" data-submit=(on(Act::Send)) class="flex gap-2 px-1.5 py-3 border-t border-app-border" {
                div class="relative flex-1 min-w-0" {
                    input id="tube-compose" aria-label=(t.s("field-chat-message", "Chat message")) type="text" dir="auto" value=(chat.draft) autocomplete="off"
                        data-input=(act(Msg::Field(Field::Chat, "$value".into()))) data-typing[chat.suggesting()] maxlength=(MAX_LENGTH) placeholder=(placeholder)
                        class="w-full px-3 py-2 rounded-app-sm text-sm border border-app-border bg-app-bg text-app-text placeholder:text-app-text-dim outline-none focus:ring-1 focus:ring-app-accent";
                    @if chat.suggesting() {
                        div role="listbox" class="surface-overlay absolute bottom-full start-0 z-50 mb-1 w-64 max-w-full overflow-hidden rounded-site-sm py-1" {
                            @for (i, (name, emoji)) in chat.suggestions.iter().enumerate() {
                                button type="button" role="option" aria-selected=((i == chat.active).to_string()) data-do=(on(Act::Suggest(i)))
                                    class={ "flex w-full items-center gap-2 px-3 py-1.5 text-left text-sm text-site-text " (if i == chat.active { "bg-site-bg-subtle" } else { "" }) } {
                                    span { (emoji) } span class="truncate text-site-text-muted" { ":" (name) ":" }
                                }
                            }
                        }
                    }
                }
                @if room.current_item.is_some() {
                    button data-key="attach" type="button" data-do=(on(Act::Attach)) aria-pressed=(chat.attach.to_string())
                        aria-label=(t.s("attach-timestamp-aria", "Attach the current playback time")) title=(t.s("attach-timestamp", "Attach the current time"))
                        class={ "shrink-0 rounded-app-sm px-2 py-2 transition-colors " (if chat.attach { "text-app-accent bg-app-accent-dim" } else { "text-app-text-dim hover:text-app-accent" }) } {
                        (icon("clock", "h-4 w-4"))
                    }
                }
                button data-key="gif" type="button" data-do=(on(Act::Gifs)) aria-label=(t.s("add-gif-aria", "Add a GIF")) class=(icon_button) { (icon("image", "h-4 w-4")) }
                div data-key="emoji" data-menu="emoji" class="relative flex shrink-0 items-center" {
                    button type="button" data-do=(on(Act::Emoji)) aria-label=(use_t("feed").s("emoji-picker-open", "Add emoji")) aria-expanded=(chat.emoji.is_some().to_string())
                        class="p-1.5 transition-colors text-app-text-dim hover:text-app-accent" { (icon("smile", "w-5 h-5")) }
                    @if let Some(picker) = &chat.emoji { (emoji_panel(picker)) }
                }
                button data-key="send" type="submit" disabled[chat.draft.trim().is_empty() || locked] aria-label=(t.s("send", "Send"))
                    class="shrink-0 rounded-app-sm px-3 py-2 transition-colors disabled:opacity-50 bg-app-accent text-app-accent-fg hover:bg-app-accent-hover" { (icon("send", "h-4 w-4")) }
            }
            @if let Some((id, x, y)) = &chat.menu {
                @let pinned = room.pinned_message.as_ref().is_some_and(|p| p.id == *id);
                div data-key="context" data-menu="context" data-motion="pop" data-state="open" class="fixed z-50 origin-top-left rounded-app-sm border border-app-border bg-app-bg shadow-app overflow-hidden py-1 min-w-35"
                    style={ "left:" (kit::js::short(*x)) "px;top:" (kit::js::short(*y)) "px" } {
                    button type="button" data-do=(on(Act::Pin((!pinned).then(|| id.clone())))) class="flex items-center gap-2 w-full px-3 py-1.5 text-sm text-app-text hover:bg-app-surface transition-colors" {
                        (icon("pin", "h-3.5 w-3.5"))
                        (if pinned { t.s("unpin-message-action", "Unpin Message") } else { t.s("pin-message-action", "Pin Message") })
                    }
                    button type="button" data-do=(on(Act::Reply(id.clone()))) class="flex items-center gap-2 w-full px-3 py-1.5 text-sm text-app-text hover:bg-app-surface transition-colors" {
                        (icon("reply", "h-3.5 w-3.5")) (t.s("reply", "Reply"))
                    }
                }
            }
        }
    }
}
