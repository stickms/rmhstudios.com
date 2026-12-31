//! The watch party inside a room (`components/rmhtube/party/`): the launcher in the room's bar, its panel with the
//! five tabs, and the timed comments and commentary over the video.
//!
//! The room page holds one [`Party`] and gives it the room as it is:
//!
//! - [`Party::follow`] after every change of the room (a snapshot, an action), and [`Party::left`] on leaving it.
//! - [`Party::heard`] for `rmhtube:party:state`.
//! - A [`Msg`] it names arrives as `super::Msg::Party` and goes to [`Party::update`].
//! - [`Party::launcher`] in the header's row of buttons, [`Party::panel`] anywhere in the app, [`Party::overlay`]
//!   inside the video's box.
//!
//! What it has to say to the reader comes back as a [`Notice`] for the page's toasts.

use kit::{Answer, Cx, Html, act, html, json, number, use_t};
use serde::{Deserialize, Serialize};

use super::parts::skeleton;
use super::party_icons::icon;
use crate::engine::party::{
    BINGO_MIN_POOL, PartyState, completed_lines, duration, make_card, media_key, parse_pool, trim,
};
use crate::engine::sync::extrapolate;
use crate::engine::types::Room;

const INPUT: &str = "w-full rounded-app-sm border border-app-border bg-app-bg px-2 py-1.5 text-sm text-app-text placeholder:text-app-text-dim";
const BTN: &str = "rounded-app-sm border border-app-border bg-app-surface-hover px-3 py-1.5 text-sm font-medium text-app-text transition-colors hover:bg-app-surface-active disabled:opacity-50";
const PRIMARY: &str = "rounded-app-sm bg-app-accent px-3 py-1.5 text-sm font-medium text-app-accent-fg transition-colors hover:bg-app-accent-hover disabled:opacity-50";
const MUTED: &str = "text-xs text-app-text-muted";
const HEADING: &str = "text-xs font-semibold uppercase tracking-wide text-app-text-dim";
const DELETE: &str = "rounded-app-sm p-1 text-app-text-muted hover:text-app-danger";

/// The viewer's own choice to see timed comments (`lib/rmhtube/party-store.ts`).
pub const SHOW_KEY: &str = "rmhtube:timed-comments";
/// The hub allows 20 queue adds a minute; stay under it.
const ADD_ALL_CAP: usize = 15;
const SHOW_FOR: f64 = 6.0;
const COMMENTARY_FOR: f64 = 8.0;
const TICK: f64 = 500.0;

mod c2s {
    pub const SYNC: &str = "rmhtube:party:sync";
    pub const PREDICT_OPEN: &str = "rmhtube:party:predict_open";
    pub const PREDICT_PICK: &str = "rmhtube:party:predict_pick";
    pub const PREDICT_RESOLVE: &str = "rmhtube:party:predict_resolve";
    pub const BINGO_START: &str = "rmhtube:party:bingo_start";
    pub const BINGO_CALL: &str = "rmhtube:party:bingo_call";
    pub const BINGO_CLAIM: &str = "rmhtube:party:bingo_claim";
    pub const BINGO_END: &str = "rmhtube:party:bingo_end";
    pub const QUEUE_ADD: &str = "rmhtube:queue:add";
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
pub enum Tab {
    #[default]
    Predict,
    Bingo,
    Later,
    Notes,
    Track,
}

#[derive(Debug, Deserialize, Serialize)]
pub enum Msg {
    Toggle,
    Close,
    Tab(Tab),
    Question(String),
    Ask,
    Stake(String),
    /// Yes or no.
    Pick(bool),
    /// Yes, no, or (none) cancelled.
    Resolve(Option<bool>),
    Pool(String),
    Start,
    Claim,
    Call(String),
    End,
    Url(String),
    SaveUrl,
    SaveCurrent,
    #[serde(skip)]
    LaterLoaded(Answer),
    #[serde(skip)]
    LaterSaved(Answer),
    Remove(String),
    QueueOne(String),
    /// One of "add all", in its turn: its address and title.
    Queue(String, String),
    AddAll,
    /// The checkbox, as `true` or `false`.
    Show(String),
    #[serde(skip)]
    Comments(String, Answer),
    Body(String),
    Post,
    #[serde(skip)]
    Posted(String, Answer),
    Unpost(String),
    #[serde(skip)]
    Tracks(String, Answer),
    Load(String),
    #[serde(skip)]
    Loaded(String, Answer),
    Stop,
    Record,
    Line(String),
    AddLine,
    Title(String),
    Save,
    #[serde(skip)]
    TrackSaved(Answer),
    Discard,
    Tick(u32),
    /// A request nobody waits for has answered.
    Done,
}

/// A toast for the page: its kind and words.
pub type Notice = (&'static str, String);

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Comment {
    id: String,
    at_sec: f64,
    body: String,
    author: String,
    mine: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
struct Saved {
    id: String,
    url: String,
    title: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
struct Row {
    id: String,
    title: String,
    author: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
struct Spoken {
    t: f64,
    text: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
struct Track {
    id: String,
    /// The video it belongs to.
    url: String,
    lines: Vec<Spoken>,
}

/// What a tab holds while it is open; another tab, or closing the panel, begins it anew.
#[derive(Default)]
struct Form {
    question: String,
    stake: Option<u32>,
    pool: String,
    url: String,
    later: Option<Vec<Saved>>,
    /// Added since the list appeared: these fade in.
    new: Vec<String>,
    body: String,
    tracks: Option<Vec<Row>>,
    recording: bool,
    spoken: Vec<Spoken>,
    line: String,
    title: String,
}

#[derive(Default)]
pub struct Party {
    state: Option<PartyState>,
    open: bool,
    tab: Tab,
    form: Form,
    show: bool,
    /// The video `comments` belong to.
    comments_for: Option<String>,
    comments: Vec<Comment>,
    track: Option<Track>,
    room: String,
    /// The playing video's key; none when it has no timeline.
    key: Option<String>,
    /// Over the video now: the comments' ids, and the commentary's line.
    showing: Vec<String>,
    spoken: Option<String>,
    /// Counts the rooms, so that an old room's clock stops.
    ticks: u32,
}

fn key_of(room: &Room) -> Option<String> {
    room.current_item.as_ref().filter(|item| !item.live).map(|item| media_key(&item.url)).filter(|k| !k.is_empty())
}

fn position(room: &Room, server_now: f64) -> f64 {
    extrapolate(&room.video_state, server_now).max(0.0)
}

fn party(msg: Msg) -> super::Msg {
    super::Msg::Party(msg)
}

fn does(msg: Msg) -> String {
    act(&party(msg))
}

/// `api` of `party-store.ts`: the answer, or the server's words.
fn refused(answer: &Answer) -> Notice {
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Said {
        error: Option<String>,
    }
    let said: Said = json::read(&answer.text).unwrap_or_default();
    let text = match said.error {
        Some(error) => error,
        None if answer.status == 0 => use_t("f-watch").s("save-failed", "Could not save").into(),
        None => format!("Request failed ({})", answer.status),
    };
    ("error", text)
}

#[derive(Serialize)]
struct Nothing {}

impl Party {
    /// `shown` is what this device keeps under [`SHOW_KEY`].
    pub fn new(shown: Option<&str>) -> Self {
        Self { show: shown != Some("off"), ..Self::default() }
    }

    /// The room is another now, or its video is: ask what that needs.
    pub fn follow(&mut self, cx: &mut Cx<super::Msg>, room: &Room) {
        if self.room != room.room_id {
            self.room.clone_from(&room.room_id);
            cx.emit(c2s::SYNC, &Nothing {});
            self.ticks += 1;
            cx.later(TICK, party(Msg::Tick(self.ticks)));
        }
        let key = key_of(room);
        if self.key == key {
            return;
        }
        self.key = key;
        if self.track.as_ref().is_some_and(|track| Some(&track.url) != self.key.as_ref()) {
            self.track = None;
        }
        self.form.tracks = None;
        self.showing.clear();
        self.spoken = None;
        self.load_comments(cx);
        self.load_tracks(cx);
    }

    /// The reader left the room. What they chose to see stays.
    pub fn left(&mut self) {
        *self = Self { show: self.show, ticks: self.ticks + 1, ..Self::default() };
    }

    /// `rmhtube:party:state`.
    pub fn heard(&mut self, data: &str) -> Option<Notice> {
        let state: PartyState = json::read(data)?;
        let before = self.state.as_ref().and_then(|s| s.bingo.as_ref()?.winner.as_ref()).map(|w| w.user_id.clone());
        let won = state.bingo.as_ref().and_then(|b| b.winner.as_ref());
        // English, as React's toast is.
        let notice = won
            .filter(|w| Some(&w.user_id) != before.as_ref())
            .map(|w| ("success", format!("Bingo! {} wins.", w.name)));
        self.state = Some(state);
        notice
    }

    /// The overlay wants the comments while they are shown; the Notes tab wants them either way.
    fn load_comments(&mut self, cx: &mut Cx<super::Msg>) {
        let notes = self.open && self.tab == Tab::Notes;
        let Some(key) = self.key.clone() else { return };
        if !(self.show || notes) || self.comments_for.as_ref() == Some(&key) {
            return;
        }
        let path = ["/api/rmhtube/timed-comments?url=", &super::encode(&key)].concat();
        cx.get(&path, move |answer| party(Msg::Comments(key, answer)));
    }

    fn load_tracks(&mut self, cx: &mut Cx<super::Msg>) {
        let Some(key) = self.key.clone() else { return };
        if !(self.open && self.tab == Tab::Track) {
            return;
        }
        let path = ["/api/rmhtube/commentary?url=", &super::encode(&key)].concat();
        cx.get(&path, move |answer| party(Msg::Tracks(key, answer)));
    }

    /// Puts what belongs on the screen at this moment over the video.
    fn tick(&mut self, at: f64) {
        let comments = if self.show && self.comments_for == self.key { &self.comments[..] } else { &[] };
        let mut showing: Vec<String> =
            comments.iter().filter(|c| c.at_sec <= at && at < c.at_sec + SHOW_FOR).map(|c| c.id.clone()).collect();
        showing.drain(..showing.len().saturating_sub(4));
        self.showing = showing;
        self.spoken = self
            .track
            .as_ref()
            .filter(|track| Some(&track.url) == self.key.as_ref())
            .and_then(|track| track.lines.iter().rfind(|l| l.t <= at && at < l.t + COMMENTARY_FOR))
            .map(|l| l.text.clone());
    }

    /// Opens the tab afresh.
    fn show_tab(&mut self, cx: &mut Cx<super::Msg>, tab: Tab) {
        self.tab = tab;
        self.form = Form::default();
        match tab {
            Tab::Later => cx.get("/api/rmhtube/watch-later", |answer| party(Msg::LaterLoaded(answer))),
            Tab::Notes => self.load_comments(cx),
            Tab::Track => self.load_tracks(cx),
            Tab::Predict | Tab::Bingo => {}
        }
    }

    fn save_later(cx: &mut Cx<super::Msg>, url: &str, title: Option<&str>) {
        #[derive(Serialize)]
        struct Body<'a> {
            url: &'a str,
            #[serde(skip_serializing_if = "Option::is_none")]
            title: Option<&'a str>,
        }
        let body = Body { url, title };
        cx.send("POST", "/api/rmhtube/watch-later", Some(&body), |answer| party(Msg::LaterSaved(answer)));
    }

    fn queue(cx: &mut Cx<super::Msg>, url: &str, title: &str) {
        #[derive(Serialize)]
        struct Add<'a> {
            url: &'a str,
            title: &'a str,
        }
        cx.emit(c2s::QUEUE_ADD, &Add { url, title });
    }

    pub fn update(&mut self, msg: Msg, cx: &mut Cx<super::Msg>, room: &Room, server_now: f64) -> Option<Notice> {
        let t = use_t("f-watch");
        match msg {
            Msg::Toggle => {
                self.open = !self.open;
                if self.open {
                    self.show_tab(cx, Tab::Predict);
                }
            }
            Msg::Close => self.open = false,
            Msg::Tab(tab) => {
                if tab != self.tab {
                    self.show_tab(cx, tab);
                }
            }
            Msg::Question(question) => self.form.question = question.chars().take(120).collect(),
            Msg::Ask => {
                #[derive(Serialize)]
                struct Ask<'a> {
                    question: &'a str,
                }
                let question = trim(&self.form.question);
                if question.encode_utf16().count() >= 3 {
                    cx.emit(c2s::PREDICT_OPEN, &Ask { question });
                    self.form.question.clear();
                }
            }
            Msg::Stake(text) => {
                let typed = trim(&text).parse::<f64>().ok().filter(|v| v.is_finite() && *v != 0.0).unwrap_or(1.0);
                self.form.stake = Some(typed.floor().max(1.0) as u32);
            }
            Msg::Pick(yes) => {
                #[derive(Serialize)]
                struct Picked {
                    choice: &'static str,
                    points: u32,
                }
                let choice = if yes { "yes" } else { "no" };
                cx.emit(c2s::PREDICT_PICK, &Picked { choice, points: self.stake() });
            }
            Msg::Resolve(outcome) => {
                #[derive(Serialize)]
                struct Resolved {
                    outcome: &'static str,
                }
                let outcome = match outcome {
                    Some(true) => "yes",
                    Some(false) => "no",
                    None => "cancel",
                };
                cx.emit(c2s::PREDICT_RESOLVE, &Resolved { outcome });
            }
            Msg::Pool(pool) => self.form.pool = pool,
            Msg::Start => {
                #[derive(Serialize)]
                struct Pool<'a> {
                    pool: Vec<&'a str>,
                }
                let pool = parse_pool(&self.form.pool);
                if pool.len() >= BINGO_MIN_POOL {
                    cx.emit(c2s::BINGO_START, &Pool { pool });
                }
            }
            Msg::Claim => cx.emit(c2s::BINGO_CLAIM, &Nothing {}),
            Msg::Call(square) => {
                #[derive(Serialize)]
                struct Square<'a> {
                    square: &'a str,
                }
                cx.emit(c2s::BINGO_CALL, &Square { square: &square });
            }
            Msg::End => cx.emit(c2s::BINGO_END, &Nothing {}),
            Msg::Url(url) => self.form.url = url,
            Msg::SaveUrl => {
                let url = trim(&self.form.url);
                if !url.is_empty() {
                    Self::save_later(cx, url, None);
                }
            }
            Msg::SaveCurrent => {
                if let Some(item) = &room.current_item {
                    Self::save_later(cx, &item.url, Some(&item.title));
                }
            }
            Msg::LaterLoaded(answer) => {
                #[derive(Deserialize)]
                struct Items {
                    items: Vec<Saved>,
                }
                self.form.later = Some(answer.found::<Items>().map(|i| i.items).unwrap_or_default());
            }
            Msg::LaterSaved(answer) => {
                #[derive(Deserialize)]
                struct One {
                    item: Saved,
                }
                let Some(One { item }) = answer.clone().found() else { return Some(refused(&answer)) };
                self.form.url.clear();
                let list = self.form.later.get_or_insert_default();
                if !list.iter().any(|i| i.id == item.id) {
                    if !list.is_empty() {
                        self.form.new.push(item.id.clone());
                    }
                    list.push(item);
                }
            }
            Msg::Remove(id) => {
                if let Some(list) = &mut self.form.later {
                    list.retain(|i| i.id != id);
                }
                let path = ["/api/rmhtube/watch-later?id=", &super::encode(&id)].concat();
                cx.send("DELETE", &path, None::<&Nothing>, |_| party(Msg::Done));
            }
            Msg::QueueOne(id) => {
                if let Some(item) = self.form.later.iter().flatten().find(|i| i.id == id) {
                    Self::queue(cx, &item.url, &item.title);
                }
            }
            Msg::Queue(url, title) => Self::queue(cx, &url, &title),
            Msg::AddAll => {
                for (n, item) in self.form.later.iter().flatten().take(ADD_ALL_CAP).enumerate() {
                    cx.later(n as f64 * 250.0, party(Msg::Queue(item.url.clone(), item.title.clone())));
                }
                return Some(("success", t.s("added-all", "Adding to the room queue…").into()));
            }
            Msg::Show(on) => {
                self.show = on == "true";
                cx.store(SHOW_KEY, if self.show { "on" } else { "off" });
                self.load_comments(cx);
                self.tick(position(room, server_now));
            }
            Msg::Comments(key, answer) => {
                #[derive(Deserialize)]
                struct Comments {
                    comments: Vec<Comment>,
                }
                if let Some(found) = answer.found::<Comments>()
                    && self.key.as_ref() == Some(&key)
                {
                    self.comments = found.comments;
                    self.comments_for = Some(key);
                }
            }
            Msg::Body(body) => self.form.body = body.chars().take(200).collect(),
            Msg::Post => {
                #[derive(Serialize)]
                #[serde(rename_all = "camelCase")]
                struct Post<'a> {
                    url: &'a str,
                    at_sec: u32,
                    body: &'a str,
                }
                let body = trim(&self.form.body);
                if let Some(key) = self.key.clone()
                    && !body.is_empty()
                {
                    let at_sec = position(room, server_now).floor() as u32;
                    let post = Post { url: &key, at_sec, body };
                    let to = key.clone();
                    cx.send("POST", "/api/rmhtube/timed-comments", Some(&post), move |answer| {
                        party(Msg::Posted(to, answer))
                    });
                }
            }
            Msg::Posted(key, answer) => {
                #[derive(Deserialize)]
                struct One {
                    comment: Comment,
                }
                let Some(One { comment }) = answer.clone().found() else { return Some(refused(&answer)) };
                if self.comments_for.as_ref() != Some(&key) {
                    self.comments.clear();
                    self.comments_for = Some(key);
                }
                if self.comments.iter().any(|c| c.mine) {
                    self.form.new.push(comment.id.clone());
                }
                let at = self.comments.partition_point(|c| c.at_sec <= comment.at_sec);
                self.comments.insert(at, comment);
                self.form.body.clear();
            }
            Msg::Unpost(id) => {
                self.comments.retain(|c| c.id != id);
                self.showing.retain(|shown| *shown != id);
                let path = ["/api/rmhtube/timed-comments?id=", &super::encode(&id)].concat();
                cx.send("DELETE", &path, None::<&Nothing>, |_| party(Msg::Done));
            }
            Msg::Tracks(key, answer) => {
                #[derive(Deserialize)]
                struct Tracks {
                    tracks: Vec<Row>,
                }
                if self.key.as_ref() == Some(&key) {
                    self.form.tracks = Some(answer.found::<Tracks>().map(|t| t.tracks).unwrap_or_default());
                }
            }
            Msg::Load(id) => {
                if let Some(key) = self.key.clone() {
                    let path = ["/api/rmhtube/commentary?id=", &super::encode(&id)].concat();
                    cx.get(&path, move |answer| party(Msg::Loaded(key, answer)));
                }
            }
            Msg::Loaded(key, answer) => {
                #[derive(Deserialize)]
                struct One {
                    track: Track,
                }
                let Some(One { track }) = answer.found() else {
                    return Some(("error", t.s("track-load-failed", "Could not load that track").into()));
                };
                if self.key.as_ref() == Some(&key) {
                    self.track = Some(Track { url: key, ..track });
                }
            }
            Msg::Stop => {
                self.track = None;
                self.spoken = None;
            }
            Msg::Record => self.form.recording = true,
            Msg::Line(line) => self.form.line = line.chars().take(200).collect(),
            Msg::AddLine => {
                let text = trim(&self.form.line);
                if !text.is_empty() {
                    let t = (position(room, server_now) * 10.0 + 0.5).floor() / 10.0;
                    self.form.spoken.push(Spoken { t, text: text.into() });
                    self.form.line.clear();
                }
            }
            Msg::Title(title) => self.form.title = title.chars().take(80).collect(),
            Msg::Save => {
                #[derive(Serialize)]
                struct New<'a> {
                    url: &'a str,
                    title: &'a str,
                    lines: &'a [Spoken],
                }
                let title = trim(&self.form.title);
                if let Some(url) = &self.key
                    && !title.is_empty()
                    && !self.form.spoken.is_empty()
                {
                    let track = New { url, title, lines: &self.form.spoken };
                    cx.send("POST", "/api/rmhtube/commentary", Some(&track), |answer| party(Msg::TrackSaved(answer)));
                }
            }
            Msg::TrackSaved(answer) => {
                #[derive(Deserialize)]
                struct One {
                    track: Row,
                }
                let Some(One { mut track }) = answer.clone().found() else { return Some(refused(&answer)) };
                track.author = t.s("track-you", "You").into();
                self.form.tracks.get_or_insert_default().insert(0, track);
                self.form.recording = false;
                self.form.spoken.clear();
                self.form.title.clear();
                return Some(("success", t.s("track-saved", "Commentary saved").into()));
            }
            Msg::Discard => {
                self.form.recording = false;
                self.form.spoken.clear();
            }
            Msg::Tick(n) => {
                if n == self.ticks {
                    self.tick(position(room, server_now));
                    cx.later(TICK, party(Msg::Tick(n)));
                }
            }
            Msg::Done => {}
        }
        None
    }

    fn stake(&self) -> u32 {
        self.form.stake.unwrap_or(10)
    }

    /// The button in the room's bar, with a dot while there is something to take part in.
    pub fn launcher(&self) -> Html {
        let title = use_t("f-watch").s("party-title", "Watch party games");
        html! {
            button type="button" data-do=(does(Msg::Toggle)) aria-expanded=(self.open.to_string())
                aria-controls=[self.open.then_some("rmhtube-party-panel")] title=(title)
                class="relative rounded-app-sm p-2 text-app-text-muted transition-colors hover:bg-app-surface-hover hover:text-app-text" {
                (icon("party-popper", "h-5 w-5"))
                @if self.state.as_ref().is_some_and(PartyState::live) {
                    span class="absolute right-1 top-1 h-2 w-2 rounded-full bg-app-accent" aria-hidden="true" {}
                }
                span class="sr-only" { (title) }
            }
        }
    }

    pub fn overlay(&self) -> Html {
        let active: Vec<&Comment> =
            self.showing.iter().filter_map(|id| self.comments.iter().find(|c| c.id == *id)).collect();
        if active.is_empty() && self.spoken.is_none() {
            return html! {};
        }
        html! {
            div data-key="party-overlay" class="pointer-events-none absolute inset-x-4 top-4 bottom-2 z-10 flex flex-col justify-between overflow-hidden" {
                ul class="flex flex-col items-end gap-1" aria-live="off" {
                    @for c in active {
                        li data-key=(c.id) class="max-w-[70%] truncate rounded-app-sm bg-app-scrim px-2 py-0.5 text-xs text-app-text" {
                            span class="text-app-text-muted" { (c.author) ": " }
                            bdi { (c.body) }
                        }
                    }
                }
                @if let Some(line) = &self.spoken {
                    p class="mx-auto max-w-[80%] rounded-app-sm bg-app-scrim px-3 py-1 text-center text-sm text-app-text" { (line) }
                }
            }
        }
    }

    pub fn panel(&self, room: &Room) -> Html {
        if !self.open {
            return html! {};
        }
        let t = use_t("f-watch");
        let title = t.s("party-title", "Watch party games");
        html! {
            div data-key="party-panel" id="rmhtube-party-panel" role="group" aria-label=(title)
                class="fixed right-3 top-16 z-50 flex max-h-[min(36rem,calc(100dvh-5rem))] w-[min(26rem,calc(100vw-1.5rem))] flex-col rounded-app app-glass" {
                div class="flex items-center justify-between gap-2 border-b border-app-border p-2" {
                    (self.tabs(title))
                    button type="button" data-do=(does(Msg::Close)) title=(t.s("close", "Close"))
                        class="shrink-0 rounded-app-sm p-1 text-app-text-muted hover:text-app-text" {
                        (icon("x", "h-4 w-4"))
                    }
                }
                div class="min-h-0 flex-1 overflow-y-auto p-3 text-sm text-app-text" {
                    @match self.tab {
                        Tab::Predict => (self.predict(room)),
                        Tab::Bingo => (self.bingo(room)),
                        Tab::Later => (self.later(room)),
                        Tab::Notes => (self.notes()),
                        Tab::Track => (self.track()),
                    }
                }
            }
        }
    }

    /// `components/ui/tabs` as an app draws it: the raised thumb, icons for names on a phone. The arrows are the kit's.
    fn tabs(&self, label: &str) -> Html {
        let t = use_t("f-watch");
        let tabs = [
            (Tab::Predict, "predict", t.s("tab-predict", "Predict"), "swords"),
            (Tab::Bingo, "bingo", t.s("tab-bingo", "Bingo"), "grid-3x3"),
            (Tab::Later, "later", t.s("tab-later", "Later"), "bookmark"),
            (Tab::Notes, "notes", t.s("tab-notes", "Notes"), "message-square-text"),
            (Tab::Track, "track", t.s("tab-track", "Track"), "mic"),
        ];
        html! {
            div role="tablist" aria-label=(label) data-slot="liquid-tabs" data-tab-size="sm" data-tab-fit="content"
                data-tab-appearance="thumb" data-tab-icon-only="" data-fade-start="false" data-fade-end="false"
                class="relative w-full min-w-0" {
                @for (tab, id, name, glyph) in tabs {
                    @let active = tab == self.tab;
                    button id={ "party-tab-" (id) } type="button" role="tab" aria-selected=(active.to_string())
                        tabindex=(if active { "0" } else { "-1" }) data-do=(does(Msg::Tab(tab))) title=(name)
                        data-has-icon="" data-tab-active=(active.to_string())
                        class={ "relative flex min-w-max shrink-0 items-center justify-center gap-1.5 rounded-[var(--tab-radius,var(--site-control-radius))] font-medium whitespace-nowrap transition-colors duration-site-fast disabled:cursor-not-allowed disabled:opacity-40 min-h-9 pointer-coarse:min-h-11 py-2 text-xs px-2.5 md:px-3 "
                            (if active { "text-[color:var(--app-text,var(--site-text))]" } else { "text-[color:var(--app-text-muted,var(--site-text-muted))] hover:text-[color:var(--app-text,var(--site-text))]" }) } {
                        @if active {
                            span aria-hidden="true" data-tab-capsule="" class="absolute inset-0" {
                                span data-tab-thumb="" class="absolute inset-0 rounded-[var(--tab-radius,var(--site-control-radius))]" {}
                            }
                        }
                        (icon(glyph, "relative z-1 shrink-0 h-[1.15rem] w-[1.15rem] md:h-4 md:w-4"))
                        span class="liquid-tabs__label relative z-1 liquid-tabs__label--compact" { (name) }
                    }
                }
            }
        }
    }

    fn predict(&self, room: &Room) -> Html {
        let t = use_t("f-watch");
        let state = self.state.as_ref();
        let pred = state.and_then(|s| s.prediction.as_ref());
        let balance = state.map_or(0.0, |s| s.balance(&room.my_user_id));
        let mine = pred.and_then(|p| p.picks.get(&room.my_user_id));
        let (yes, no) = pred.map_or((0.0, 0.0), |p| p.totals());
        let open = pred.is_some_and(|p| p.status == "open");
        let choice = |yes: bool| if yes { t.s("yes", "Yes") } else { t.s("no", "No") };
        let ask = t.s("predict-ask-label", "Yes/no question");
        html! {
            div data-key="predict" class="space-y-4" {
                p class=(MUTED) { (t.s("predict-hint", "Play with session points, not coins. Everyone starts with 100.")) }
                @if room.is_host() && !open {
                    form class="flex gap-2" data-submit=(does(Msg::Ask)) {
                        input class=(INPUT) value=(self.form.question) maxlength="120" data-input=(does(Msg::Question("$value".into())))
                            placeholder=(t.s("predict-ask-placeholder", "Does the hero survive?")) aria-label=(ask);
                        button type="submit" class=(PRIMARY) { (t.s("predict-ask", "Ask")) }
                    }
                }
                @if let Some(pred) = pred {
                    div class="space-y-2 rounded-app-sm border border-app-border p-3" {
                        p class="font-medium" { (pred.question) }
                        p class=(MUTED) {
                            (t.with("predict-totals", "Yes {{yes}} pts · No {{no}} pts", &[("yes", &number(yes)), ("no", &number(no))]))
                        }
                        @if open && mine.is_none() {
                            div class="flex items-center gap-2" {
                                input type="number" min="1" max=(kit::js::short(balance)) value=(self.stake())
                                    data-change=(does(Msg::Stake("$value".into()))) class={ (INPUT) " w-20" }
                                    aria-label=(t.s("predict-stake", "Points to stake"));
                                @for yes in [true, false] {
                                    button type="button" class=(BTN) disabled[f64::from(self.stake()) > balance]
                                        data-do=(does(Msg::Pick(yes))) { (choice(yes)) }
                                }
                            }
                        }
                        @if let Some(pick) = mine {
                            p class=(MUTED) {
                                (t.count("predict-your-pick", "You picked {{choice}} for {{points}} pt.",
                                    "You picked {{choice}} for {{points}} pts.", pick.points as i64)
                                    .replace("{{choice}}", choice(pick.choice == "yes"))
                                    .replace("{{points}}", &kit::js::short(pick.points)))
                            }
                        }
                        @if pred.status == "resolved" {
                            p class="font-medium" {
                                (if pred.outcome.as_deref() == Some("yes") { t.s("predict-resolved-yes", "Result: Yes") }
                                    else { t.s("predict-resolved-no", "Result: No") })
                            }
                        }
                        @if pred.status == "cancelled" {
                            p class=(MUTED) { (t.s("predict-cancelled", "Cancelled — points refunded.")) }
                        }
                        @if room.is_host() && open {
                            div class="flex flex-wrap gap-2 pt-1" {
                                button type="button" class=(PRIMARY) data-do=(does(Msg::Resolve(Some(true)))) {
                                    (t.s("predict-resolve-yes", "Resolve Yes"))
                                }
                                button type="button" class=(PRIMARY) data-do=(does(Msg::Resolve(Some(false)))) {
                                    (t.s("predict-resolve-no", "Resolve No"))
                                }
                                button type="button" class=(BTN) data-do=(does(Msg::Resolve(None))) {
                                    (t.s("predict-cancel", "Cancel"))
                                }
                            }
                        }
                    }
                }
                @if pred.is_none() && !room.is_host() {
                    p class=(MUTED) { (t.s("predict-waiting", "Waiting for the host to ask a question.")) }
                }
                div {
                    h4 class={ "mb-1 " (HEADING) } { (t.s("leaderboard", "Room leaderboard")) }
                    ol class="space-y-1" {
                        @for (i, row) in state.map(PartyState::board).unwrap_or_default().into_iter().enumerate() {
                            li class="flex justify-between gap-2" {
                                span class="truncate" { (i + 1) ". " (row.name) }
                                span class="tabular-nums text-app-text-muted" { (kit::js::short(row.points)) }
                            }
                        }
                    }
                }
            }
        }
    }

    fn bingo(&self, room: &Room) -> Html {
        let t = use_t("f-watch");
        let Some(bingo) = self.state.as_ref().and_then(|s| s.bingo.as_ref()) else {
            if !room.is_host() {
                return html! {
                    p data-key="bingo" class=(MUTED) { (t.s("bingo-waiting", "No bingo game yet. The host can start one.")) }
                };
            }
            let count = parse_pool(&self.form.pool).len();
            return html! {
                form data-key="bingo-new" class="space-y-2" data-submit=(does(Msg::Start)) {
                    p class=(MUTED) {
                        (t.with("bingo-pool-hint", "One square per line, at least {{min}}. Everyone gets their own card.", &[("min", &BINGO_MIN_POOL)]))
                    }
                    textarea dir="auto" class={ (INPUT) " h-40" } data-input=(does(Msg::Pool("$value".into())))
                        aria-label=(t.s("bingo-pool-label", "Bingo squares")) { (self.form.pool) }
                    div class="flex items-center justify-between" {
                        span class=(MUTED) { (t.count("bingo-count", "{{count}} square", "{{count}} squares", count as i64)) }
                        button type="submit" class=(PRIMARY) disabled[count < BINGO_MIN_POOL] { (t.s("bingo-start", "Start bingo")) }
                    }
                }
            };
        };
        let card = (!bingo.pool.is_empty() && !bingo.seed.is_empty())
            .then(|| make_card(&bingo.pool, &bingo.seed, &room.my_user_id))
            .flatten();
        let lines = card.as_deref().map(|card| completed_lines(card, &bingo.called)).unwrap_or_default();
        let called = |square: &str| bingo.called.iter().any(|c| c == square);
        html! {
            div data-key="bingo" class="space-y-3" {
                @if let Some(winner) = &bingo.winner {
                    p class="rounded-app-sm bg-app-accent-dim p-2 text-center font-medium" {
                        (t.with("bingo-winner", "Bingo! {{name}} wins.", &[("name", &winner.name)]))
                    }
                }
                @if let Some(card) = &card {
                    div class="grid grid-cols-5 gap-1" role="grid" aria-label=(t.s("bingo-card", "Your bingo card")) {
                        @for (i, cell) in card.iter().enumerate() {
                            @let marked = cell.is_none_or(called);
                            div role="gridcell" class={ "flex aspect-square items-center justify-center overflow-hidden rounded-app-sm border p-0.5 text-center text-xs leading-tight "
                                (if lines.iter().any(|line| line.contains(&i)) { "border-app-accent bg-app-accent text-app-accent-fg" }
                                    else if marked { "border-app-accent bg-app-accent-dim" }
                                    else { "border-app-border bg-app-bg" }) } {
                                (cell.unwrap_or_else(|| t.s("bingo-free", "FREE")))
                            }
                        }
                    }
                }
                @if bingo.winner.is_none() {
                    button type="button" class={ (PRIMARY) " w-full" } disabled[lines.is_empty()] data-do=(does(Msg::Claim)) {
                        (t.s("bingo-claim", "Bingo!"))
                    }
                }
                @if room.is_host() {
                    div class="space-y-2" {
                        h4 class=(HEADING) { (t.s("bingo-call", "Call squares")) }
                        div class="flex max-h-40 flex-wrap gap-1 overflow-y-auto" {
                            @for square in &bingo.pool {
                                button data-key=(square) type="button" aria-pressed=(called(square).to_string())
                                    disabled[bingo.winner.is_some()] data-do=(does(Msg::Call(square.clone())))
                                    class={ "rounded-app-sm border px-2 py-0.5 text-xs transition-colors "
                                        (if called(square) { "border-app-accent bg-app-accent-dim" } else { "border-app-border hover:bg-app-surface-hover" }) } {
                                    (square)
                                }
                            }
                        }
                        button type="button" class=(BTN) data-do=(does(Msg::End)) { (t.s("bingo-end", "End game")) }
                    }
                }
            }
        }
    }

    fn later(&self, room: &Room) -> Html {
        let t = use_t("f-watch");
        let paste = t.s("later-url", "Paste a video URL");
        html! {
            div data-key="later" class="space-y-3" {
                form class="flex gap-2" data-submit=(does(Msg::SaveUrl)) {
                    input class=(INPUT) type="url" value=(self.form.url) data-input=(does(Msg::Url("$value".into())))
                        placeholder=(paste) aria-label=(paste);
                    button type="submit" class=(BTN) title=(t.s("later-add", "Save for later")) { (icon("plus", "h-4 w-4")) }
                }
                @if room.current_item.is_some() {
                    button type="button" class=(BTN) data-do=(does(Msg::SaveCurrent)) {
                        (t.s("later-save-current", "Save what is playing"))
                    }
                }
                @match &self.form.later {
                    None => (waiting(t.s("loading", "Loading…"), html! {
                        @for i in 0..2 {
                            li class="flex items-center gap-2" {
                                div class="flex min-w-0 flex-1 items-center" { (skeleton(if i == 1 { "h-3.5 w-2/5" } else { "h-3.5 w-3/5" })) }
                                (skeleton("h-8 w-16"))
                                (skeleton("size-6"))
                            }
                        }
                    })),
                    Some(items) if items.is_empty() => {
                        p class={ (MUTED) " arrive" } { (t.s("later-empty", "Nothing saved yet.")) }
                    }
                    Some(items) => {
                        @if room.is_host() {
                            button type="button" class={ (PRIMARY) " arrive" } data-do=(does(Msg::AddAll)) {
                                (t.s("later-add-all", "Add all to this room’s queue"))
                            }
                        }
                        ul class="space-y-1 arrive" {
                            @for item in items {
                                li data-key=(item.id) class={ "flex items-center gap-2" (if self.form.new.contains(&item.id) { " arrive" } else { "" }) } {
                                    span class="min-w-0 flex-1 truncate" title=(item.url) { (item.title) }
                                    button type="button" class=(BTN) data-do=(does(Msg::QueueOne(item.id.clone()))) {
                                        (t.s("later-queue", "Queue"))
                                    }
                                    button type="button" class=(DELETE) data-do=(does(Msg::Remove(item.id.clone())))
                                        title=(t.s("remove", "Remove")) { (icon("trash-2", "h-4 w-4")) }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    fn notes(&self) -> Html {
        let t = use_t("f-watch");
        if self.key.is_none() {
            return html! {
                p data-key="notes" class=(MUTED) { (t.s("notes-none", "Timed comments need a video with a timeline.")) }
            };
        }
        let mine = if self.comments_for == self.key { &self.comments[..] } else { &[] };
        let hint = t.s("notes-placeholder", "Comment at this moment");
        html! {
            div data-key="notes" class="space-y-3" {
                label class="flex items-center gap-2" {
                    input type="checkbox" checked[self.show] data-change=(does(Msg::Show("$value".into())));
                    (t.s("notes-show", "Show timed comments over the video"))
                }
                form class="flex gap-2" data-submit=(does(Msg::Post)) {
                    input class=(INPUT) value=(self.form.body) maxlength="200" data-input=(does(Msg::Body("$value".into())))
                        placeholder=(hint) aria-label=(hint);
                    button type="submit" class=(PRIMARY) { (t.s("notes-post", "Post")) }
                }
                p class=(MUTED) { (t.s("notes-hint", "Pinned to the playhead; later viewers of this video see it at that moment.")) }
                ul class="space-y-1 arrive" {
                    @for c in mine.iter().filter(|c| c.mine) {
                        li data-key=(c.id) class={ "flex items-center gap-2" (if self.form.new.contains(&c.id) { " arrive" } else { "" }) } {
                            span class="w-12 shrink-0 tabular-nums text-app-text-muted" { (duration(c.at_sec)) }
                            span dir="auto" class="min-w-0 flex-1 truncate" { (c.body) }
                            button type="button" class=(DELETE) data-do=(does(Msg::Unpost(c.id.clone())))
                                title=(t.s("remove", "Remove")) { (icon("trash-2", "h-4 w-4")) }
                        }
                    }
                }
            }
        }
    }

    fn track(&self) -> Html {
        let t = use_t("f-watch");
        if self.key.is_none() {
            return html! {
                p data-key="track" class=(MUTED) { (t.s("track-none", "Commentary needs a video with a timeline.")) }
            };
        }
        let say = t.s("track-line", "Say something at this moment");
        let name = t.s("track-title", "Track title");
        let loaded = self.track.as_ref().map(|track| track.id.as_str());
        html! {
            div data-key="track" class="space-y-4" {
                section class="space-y-1" {
                    h4 class=(HEADING) { (t.s("track-play", "Play alongside")) }
                    @match &self.form.tracks {
                        None => (waiting(t.s("loading", "Loading…"), html! {
                            li class="flex items-center gap-2" {
                                div class="flex min-w-0 flex-1 items-center" { (skeleton("h-3.5 w-1/2")) }
                                (skeleton("h-8 w-14"))
                            }
                        })),
                        Some(rows) if rows.is_empty() => {
                            p class={ (MUTED) " arrive" } { (t.s("track-empty", "No commentary for this video yet.")) }
                        }
                        Some(rows) => {
                            ul class="space-y-1 arrive" {
                                @for row in rows {
                                    li data-key=(row.id) class="flex items-center gap-2" {
                                        span class="min-w-0 flex-1 truncate" { (row.title) " " span class=(MUTED) { "· " (row.author) } }
                                        @if loaded == Some(row.id.as_str()) {
                                            button type="button" class=(BTN) data-do=(does(Msg::Stop)) { (t.s("track-stop", "Stop")) }
                                        } @else {
                                            button type="button" class=(BTN) data-do=(does(Msg::Load(row.id.clone()))) { (t.s("track-load", "Load")) }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                section class="space-y-2" {
                    h4 class=(HEADING) { (t.s("track-record", "Record yours")) }
                    @if !self.form.recording {
                        button type="button" class=(BTN) data-do=(does(Msg::Record)) { (t.s("track-start", "Start a track")) }
                    } @else {
                        form class="flex gap-2" data-submit=(does(Msg::AddLine)) {
                            input class=(INPUT) value=(self.form.line) maxlength="200" data-input=(does(Msg::Line("$value".into())))
                                placeholder=(say) aria-label=(say);
                            button type="submit" class=(BTN) { (t.s("track-add", "Add")) }
                        }
                        ul class="max-h-32 space-y-0.5 overflow-y-auto" {
                            @for line in &self.form.spoken {
                                li class="flex gap-2" {
                                    span class="w-12 shrink-0 tabular-nums text-app-text-muted" { (duration(line.t)) }
                                    span class="truncate" { (line.text) }
                                }
                            }
                        }
                        div class="flex gap-2" {
                            input class=(INPUT) value=(self.form.title) maxlength="80" data-input=(does(Msg::Title("$value".into())))
                                placeholder=(name) aria-label=(name);
                            button type="button" class=(PRIMARY) data-do=(does(Msg::Save))
                                disabled[trim(&self.form.title).is_empty() || self.form.spoken.is_empty()] {
                                (t.s("track-save", "Save"))
                            }
                            button type="button" class=(BTN) data-do=(does(Msg::Discard)) { (t.s("track-discard", "Discard")) }
                        }
                    }
                }
            }
        }
    }
}

/// A list on its way, in its rows' shape, with the wait announced and not printed.
fn waiting(announced: &str, rows: Html) -> Html {
    html! {
        div aria-busy="true" {
            p role="status" class="sr-only" { (announced) }
            ul aria-hidden="true" class="space-y-1" { (rows) }
        }
    }
}
