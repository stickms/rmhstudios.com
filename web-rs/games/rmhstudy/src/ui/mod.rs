//! The app's state and what changes it (`lib/rmhstudy/store.ts`, `socket.ts` and the pages' own). Its four pages are one
//! document, as in React, so that the room and its connection are kept between them.

mod chrome;
mod fmt;
mod glue;
pub mod history;
mod icons;
pub mod landing;
pub mod planner;
mod quiz;
pub mod room;
pub mod wire;

use kit::{Cx, Game, Html, Key, Live, Start, act, html, use_t};
use serde::{Deserialize, Serialize};

use wire::{ChatLine, PeerWait, Phase, PhaseDone, Room, Task, Timer};

pub const HUB_PATH: &str = "/socket/";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Route {
    /// Before the address is known: the first frame.
    #[default]
    Start,
    Landing,
    Room(String),
    History,
    Planner,
}

impl Route {
    fn of(path: &str) -> Route {
        match path.trim_end_matches('/').strip_prefix("/rmhstudy").unwrap_or_default().trim_start_matches('/') {
            "" => Route::Landing,
            "history" => Route::History,
            "planner" => Route::Planner,
            code => Route::Room(code.to_uppercase()),
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
pub enum Status {
    #[default]
    Idle,
    Connecting,
    Connected,
    Reconnecting,
    /// This build has no hub.
    Failed,
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Debug)]
pub enum Kind {
    Success,
    Error,
    Warning,
    Info,
}

pub struct Toast {
    pub id: u32,
    pub kind: Kind,
    pub text: String,
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    /// The address changed, or was first read.
    Went {
        path: String,
        search: String,
    },
    Heard {
        name: String,
        data: String,
    },
    Connected {
        again: bool,
    },
    Lost,
    /// Once a second, while the loop of this number is the one that runs.
    Tick(u32),
    Toast(Kind, String),
    Dismiss(u32),
    Back,
    /// What the reader did on a page.
    Landing(landing::Msg),
    Room(room::Msg),
    History(history::Msg),
    Planner(planner::Msg),
    /// Escape, on what stands over the page.
    Escape,
}

#[derive(Default)]
pub struct App {
    pub route: Route,
    pub status: Status,
    pub room: Option<Room>,
    pub tasks: Vec<Task>,
    pub quiz: Option<quiz::Quiz>,
    pub waiting: Option<PeerWait>,
    pub landing: landing::Landing,
    pub room_page: room::RoomPage,
    pub history: history::History,
    pub planner: planner::Planner,
    pub toasts: Vec<Toast>,
    toast_next: u32,
    /// `app-light`, the default, `app-high-contrast` or the dark ramp.
    theme: &'static str,
    /// Whether the hub has been joined by this document.
    on_hub: bool,
    has_hub: bool,
    /// The room to join when the hub is there, and the study-buddy match that opens it.
    pending: Option<String>,
    match_id: Option<String>,
    /// The hour cycle the reader chose, and whether they asked for the timer's notification.
    hour12: Option<bool>,
    notifies: bool,
    /// What the notification last said.
    notified: Option<(Phase, bool, String)>,
    ticks: u32,
    pub now: f64,
}

#[derive(Default, Deserialize)]
struct Stored {
    #[serde(default)]
    state: StoredState,
}
#[derive(Default, Deserialize)]
struct StoredState {
    #[serde(default)]
    settings: StoredSettings,
}
#[derive(Default, Deserialize)]
struct StoredSettings {
    #[serde(default)]
    theme: Option<String>,
}
#[derive(Default, Deserialize)]
struct Access {
    #[serde(default)]
    clock: Option<String>,
    #[serde(default)]
    activity: Option<bool>,
}

impl App {
    pub fn toast(&mut self, kind: Kind, text: impl Into<String>, cx: &mut Cx<Msg>) {
        self.toast_next += 1;
        let id = self.toast_next;
        if self.toasts.len() >= 5 {
            self.toasts.remove(0);
        }
        self.toasts.push(Toast { id, kind, text: text.into() });
        cx.later(if kind == Kind::Error { 6000.0 } else { 4000.0 }, Msg::Dismiss(id));
    }

    /// Joins the hub once; after that it keeps itself connected.
    pub fn ensure_hub(&mut self, cx: &mut Cx<Msg>) {
        if self.on_hub {
            return;
        }
        if !self.has_hub {
            self.status = Status::Failed;
            return;
        }
        self.on_hub = true;
        self.status = Status::Connecting;
        cx.join(HUB_PATH, |what| match what {
            Live::Connected { again } => Msg::Connected { again },
            Live::Lost => Msg::Lost,
            Live::Event(name, data) => Msg::Heard { name, data },
        });
    }

    pub fn connected(&self) -> bool {
        self.status == Status::Connected
    }

    pub fn join_room(&self, code: &str, cx: &mut Cx<Msg>) {
        cx.emit(
            "rmhstudy:room:join",
            &wire::Join { room_code: code, match_id: self.match_id.as_deref(), time_zone: fmt::time_zone() },
        );
    }

    /// Shows another of the app's pages, in the address bar too.
    pub fn go(&mut self, to: Route, replace: bool, cx: &mut Cx<Msg>) {
        let path = match &to {
            Route::History => "/rmhstudy/history".to_owned(),
            Route::Planner => "/rmhstudy/planner".to_owned(),
            Route::Room(code) => ["/rmhstudy/", code].concat(),
            Route::Landing | Route::Start => "/rmhstudy".to_owned(),
        };
        glue::address(cx, path, replace);
        self.arrive(to, cx);
    }

    fn arrive(&mut self, to: Route, cx: &mut Cx<Msg>) {
        let from = std::mem::replace(&mut self.route, to.clone());
        if from == to {
            return;
        }
        self.room_page = room::RoomPage::default();
        match to {
            Route::Landing => {
                // Somebody who has a room is taken back to it.
                if let Some(code) = self.room.as_ref().map(|room| room.code.clone()) {
                    self.go(Route::Room(code), true, cx);
                    return;
                }
                glue::title(cx, "RMH Study");
                self.ensure_hub(cx);
                landing::arrive(self, cx);
            }
            Route::Room(code) => {
                glue::title(cx, "Study Room");
                if self.room.as_ref().is_some_and(|room| room.code != code) {
                    self.leave_room();
                }
                self.pending = Some(code.clone());
                self.ensure_hub(cx);
                if self.connected() && self.room.is_none() {
                    self.join_room(&code, cx);
                }
            }
            Route::History => {
                glue::title(cx, "Focus History");
                history::arrive(self, cx);
            }
            Route::Planner => {
                glue::title(cx, "Study Planner");
                planner::arrive(self, cx);
            }
            Route::Start => {}
        }
    }

    /// `leaveRoom` of the store.
    pub fn leave_room(&mut self) {
        self.room = None;
        self.tasks.clear();
        self.quiz = None;
        self.pending = None;
    }

    /// Keeps the one notification in step with the timer: on a change of phase, never each second.
    fn notify(&mut self, cx: &mut Cx<Msg>) {
        if !self.notifies {
            return;
        }
        let now = self
            .room
            .as_ref()
            .filter(|room| room.timer.phase != Phase::Idle && matches!(self.route, Route::Room(_)))
            .map(|room| (room.timer.phase, room.timer.is_paused, room.code.clone()));
        if now == self.notified {
            return;
        }
        self.notified = now;
        let shown = self.room.as_ref().filter(|_| self.notified.is_some()).map(|room| {
            let t = use_t("f-access");
            let label = match room.timer.phase {
                Phase::Working => t.s("act-focus", "Focus time"),
                Phase::ShortBreak => t.s("act-short", "Short break"),
                _ => t.s("act-long", "Long break"),
            };
            let left = room.timer.remaining_ms;
            let body = if room.timer.is_paused {
                let mins = (left / 60_000.0).ceil().max(1.0);
                t.with("act-paused", "{{phase}} paused, {{minutes}} min left", &[("phase", &label), ("minutes", &mins)])
            } else {
                let time = fmt::clock(self.now + left, self.hour12);
                t.with("act-running", "{{phase}} until {{time}}", &[("phase", &label), ("time", &time)])
            };
            (t.s("act-title", "RMHStudy timer").to_owned(), body.into_owned(), ["/rmhstudy/", &room.code].concat())
        });
        glue::activity(cx, shown);
    }

    fn heard(&mut self, name: &str, data: &str, cx: &mut Cx<Msg>) {
        match name {
            "rmhstudy:room:state" => {
                let Some(state) = kit::json::read::<Room>(data) else { return };
                if self.room.is_none() {
                    self.tasks.clear();
                    self.room_page.chat_seen = state.chat.len();
                }
                let code = state.code.clone();
                let chat = state.chat.len();
                self.room = Some(state);
                self.room_page.chat_grew(chat);
                self.pictures(cx);
                // A room made or joined from the landing, or for a block of the planner.
                let wanted = match &self.route {
                    Route::Landing => true,
                    Route::Planner => self.planner.opening,
                    _ => false,
                };
                if wanted {
                    self.planner.opening = false;
                    self.go(Route::Room(code), false, cx);
                }
            }
            "rmhstudy:room:chat" => {
                let (Some(room), Some(line)) = (self.room.as_mut(), kit::json::read::<ChatLine>(data)) else { return };
                if room.chat.len() > 199 {
                    room.chat.drain(..room.chat.len() - 199);
                }
                room.chat.push(line);
                self.room_page.chat_added(1);
                glue::follow_chat(cx);
                self.pictures(cx);
            }
            "rmhstudy:chat:reaction" => {
                let (Some(room), Some(change)) = (self.room.as_mut(), kit::json::read::<wire::Reaction>(data)) else {
                    return;
                };
                if let Some(line) = room.chat.iter_mut().find(|line| line.id == change.message_id) {
                    line.reactions = change.reactions;
                }
            }
            "rmhstudy:room:browse_result" => {
                if let Some(found) = kit::json::read::<wire::Browse>(data) {
                    self.landing.rooms = found.rooms.unwrap_or_default();
                }
            }
            "rmhstudy:peers:waiting" => {
                self.waiting = kit::json::read::<PeerWait>(data).filter(|wait| !wait.peers.is_empty());
            }
            "rmhstudy:timer:tick" => {
                if let (Some(room), Some(timer)) = (self.room.as_mut(), kit::json::read::<Timer>(data)) {
                    room.timer = timer;
                }
            }
            "rmhstudy:timer:phaseComplete" => {
                let Some(done) = kit::json::read::<PhaseDone>(data) else { return };
                // As React says it: these two are in no catalog.
                if done.completed_phase == Phase::Working {
                    self.toast(Kind::Success, "Focus session complete! Time for a break.", cx);
                } else {
                    self.toast(Kind::Info, "Break is over! Ready to focus?", cx);
                }
            }
            "rmhstudy:timer:paused" => {
                if let (Some(room), Some(paused)) = (self.room.as_mut(), kit::json::read::<wire::Paused>(data)) {
                    room.timer.phase = paused.phase;
                    room.timer.remaining_ms = paused.remaining_ms;
                    room.timer.is_paused = true;
                }
            }
            "rmhstudy:timer:reset" => {
                if let Some(room) = self.room.as_mut() {
                    let total = room.settings.sessions_before_long_break;
                    room.timer = Timer { total_sessions: total, ..Timer::default() };
                }
            }
            "rmhstudy:task:list" => {
                if let Some(list) = kit::json::read::<wire::Tasks>(data) {
                    self.tasks = list.tasks;
                }
            }
            "rmhstudy:quiz:question" | "rmhstudy:quiz:reveal" | "rmhstudy:quiz:end" | "rmhstudy:quiz:state" => {
                quiz::heard(&mut self.quiz, name, data);
            }
            "rmhstudy:room:kicked" => {
                self.leave_room();
                // As React says it: in no catalog.
                self.toast(Kind::Warning, "You have been kicked from the room.", cx);
                if matches!(self.route, Route::Room(_)) {
                    self.go(Route::Landing, true, cx);
                }
            }
            "rmhstudy:error" => {
                let said = kit::json::read::<wire::Problem>(data).and_then(|e| e.message);
                self.planner.opening = false;
                self.toast(Kind::Error, said.unwrap_or_else(|| "An error occurred.".to_owned()), cx);
            }
            _ => {}
        }
    }

    /// Asks for the picture of each Tenor page the chat links to.
    fn pictures(&mut self, cx: &mut Cx<Msg>) {
        let Some(room) = &self.room else { return };
        let shared: Vec<String> = room
            .chat
            .iter()
            .flat_map(|line| crate::engine::media::embeds(&line.message))
            .filter(|embed| embed.direct.is_none())
            .map(|embed| embed.original.to_owned())
            .collect();
        for url in shared {
            room::update(self, room::Msg::Resolve(url), cx);
        }
    }

    fn view_page(&self) -> Html {
        match &self.route {
            Route::Start => html! {},
            Route::Landing => landing::view(self),
            Route::Room(code) => room::view(self, code),
            Route::History => history::view(self),
            Route::Planner => planner::view(self),
        }
    }
}

impl Game for App {
    const ID: &'static str = "rmhstudy";
    const NAME: &'static str = "RMH Study";
    type Msg = Msg;

    fn cover() -> Html {
        html! { div class="app-theme app-wash rmhstudy-theme app-light" data-tier="app" {} }
    }

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        let stored: Stored = start.read_json("rmhstudy-settings").unwrap_or_default();
        let access: Access = start.read_json("rmh-access").unwrap_or_default();
        let theme = match stored.state.settings.theme.as_deref() {
            None | Some("light") => "app-light",
            Some("high-contrast") => "app-high-contrast",
            Some(_) => "",
        };
        let app = App {
            theme,
            has_hub: start.has_hub(),
            match_id: start.query("bd").map(str::to_owned),
            hour12: match access.clock.as_deref() {
                Some("12") => Some(true),
                Some("24") => Some(false),
                _ => None,
            },
            notifies: access.activity == Some(true),
            now: cx.clock,
            ..App::default()
        };
        glue::begin(cx);
        cx.later(1000.0, Msg::Tick(0));
        app
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        self.now = cx.clock;
        match msg {
            Msg::Went { path, search } => {
                let found = search.split('&').find_map(|pair| pair.strip_prefix("bd="));
                self.match_id = found.map(str::to_owned);
                self.arrive(Route::of(&path), cx);
            }
            Msg::Heard { name, data } => self.heard(&name, &data, cx),
            Msg::Connected { .. } => {
                self.status = Status::Connected;
                let code = self.room.as_ref().map(|room| room.code.clone()).or_else(|| self.pending.clone());
                match code {
                    Some(code) => self.join_room(&code, cx),
                    None if self.route == Route::Landing => cx.emit("rmhstudy:room:browse", &wire::Nothing {}),
                    None => {}
                }
                planner::connected(self, cx);
            }
            Msg::Lost => {
                self.status = Status::Reconnecting;
                self.waiting = None;
            }
            Msg::Tick(n) => {
                if n == self.ticks {
                    self.ticks += 1;
                    cx.later(1000.0, Msg::Tick(self.ticks));
                    if self.route == Route::Landing {
                        landing::tick(self, self.ticks, cx);
                    }
                }
            }
            Msg::Toast(kind, text) => self.toast(kind, text, cx),
            Msg::Dismiss(id) => self.toasts.retain(|toast| toast.id != id),
            Msg::Back => match self.route {
                Route::Room(_) => room::update(self, room::Msg::Leave, cx),
                _ => glue::back(cx, if self.route == Route::Landing { "/apps" } else { "/rmhstudy" }),
            },
            Msg::Landing(msg) => landing::update(self, msg, cx),
            Msg::Room(msg) => room::update(self, msg, cx),
            Msg::History(msg) => history::update(self, msg, cx),
            Msg::Planner(msg) => planner::update(self, msg, cx),
            Msg::Escape => self.room_page.close(),
        }
        self.notify(cx);
    }

    fn view(&self) -> Html {
        html! {
            div class={ "app-theme app-wash rmhstudy-theme " (self.theme) } data-tier="app" {
                (chrome::toasts(self))
                (chrome::banner(self.status))
                div data-key=(match &self.route {
                    Route::Start => "start",
                    Route::Landing => "landing",
                    Route::Room(_) => "room",
                    Route::History => "history",
                    Route::Planner => "planner",
                }) { (self.view_page()) }
                (chrome::peers(self))
            }
        }
    }

    fn key(&self, key: &Key) -> Option<Msg> {
        (key.key == "Escape" && key.dialog).then_some(Msg::Escape)
    }
}

/// What a button says to the app.
pub(crate) fn landing_act(msg: landing::Msg) -> String {
    act(&Msg::Landing(msg))
}
pub(crate) fn room_act(msg: room::Msg) -> String {
    act(&Msg::Room(msg))
}
pub(crate) fn history_act(msg: history::Msg) -> String {
    act(&Msg::History(msg))
}
pub(crate) fn planner_act(msg: planner::Msg) -> String {
    act(&Msg::Planner(msg))
}
