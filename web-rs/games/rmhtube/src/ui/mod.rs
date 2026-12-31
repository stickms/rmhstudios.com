//! The landing page's state and what happens to it, and the watch room beside it (`room`). The party pages are
//! React's (docs/web-rs.md).

mod api;
pub mod bridge;
mod dates;
mod icons;
mod landing;
mod panels;
mod parts;
pub mod room;
pub mod party;
mod party_icons;
mod party_page;
mod party_report;

pub use dates::relative_start;
use kit::{Answer, Cx, Game, Html, Key, Live, Start, json, use_t};
use serde::{Deserialize, Serialize};

use crate::engine::settings::{KEY, Own};
use crate::engine::types::{PublicRoom, VisitStatus};
use api::{Hosts, Parties, Party, Person, Refusal, Saved, Watching};
use parts::Toast;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Status {
    Idle,
    Connecting,
    Connected,
    Reconnecting,
}

#[derive(Debug)]
pub enum Loaded<T> {
    Waiting,
    Failed,
    Ready(T),
}

impl<T> Loaded<T> {
    fn from(found: Option<T>) -> Self {
        found.map_or(Self::Failed, Self::Ready)
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub enum Field {
    Name,
    Description,
    When,
    Max,
    Video,
}

pub struct Schedule {
    name: String,
    description: String,
    when: String,
    public: bool,
    max: String,
    video: String,
    saving: bool,
    error: Option<String>,
    /// The party being changed: its code and the start it has, which is sent only if it is another.
    edit: Option<(String, String)>,
}

impl Default for Schedule {
    fn default() -> Self {
        Self {
            name: String::new(),
            description: String::new(),
            when: String::new(),
            public: true,
            max: "20".into(),
            video: String::new(),
            saving: false,
            error: None,
            edit: None,
        }
    }
}

impl Schedule {
    fn members(&self) -> Option<u32> {
        self.max.parse().ok().filter(|m| (2..=50).contains(m))
    }
    fn can_save(&self) -> bool {
        !self.name.trim().is_empty()
            && dates::utc(&self.when).is_some()
            && (self.edit.is_some() || self.members().is_some())
            && !self.saving
    }
}

pub enum Dialog {
    Schedule(Box<Schedule>),
    ConfirmClear,
    ConfirmCancel,
    Report(Box<party_report::Form>),
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    #[serde(skip)]
    Live(Live),
    /// The ten seconds between two looks at the public rooms; the count drops a wait that was overtaken.
    Poll(u32),
    Browse,
    Create,
    Code(String),
    SubmitJoin,
    Join(String),
    /// A public room: its code goes into the field too.
    Pick(String),
    Favorite(String),
    Dismiss(u32),
    Gone(u32),
    LoadParties,
    #[serde(skip)]
    Parties(Answer),
    LoadHosts,
    #[serde(skip)]
    Hosts(Answer),
    Subscribe(String, bool),
    #[serde(skip)]
    Subscribed(Box<(String, bool, Answer)>),
    LoadStats,
    #[serde(skip)]
    Stats(Answer),
    Pause(bool),
    #[serde(skip)]
    Paused(Answer),
    AskClear,
    Clear,
    #[serde(skip)]
    Cleared(Answer),
    OpenSchedule,
    Field(Field, String),
    TogglePublic,
    SaveParty,
    #[serde(skip)]
    PartySaved(Answer),
    PartyPage(party_page::Msg),
    /// The watch party inside a room (`party.rs`).
    Party(party::Msg),
    Close,
    Room(Box<room::Msg>),
}

pub struct Stage {
    /// The watch room, when the address is one's.
    pub room: Option<Box<room::RoomUi>>,
    /// The viewer's subtitle choice, as stored.
    kept_subtitles: Option<String>,
    /// Whether the viewer keeps timed comments off, as stored.
    kept_timed: Option<String>,
    status: Status,
    own: Own,
    code: String,
    rooms: Vec<PublicRoom>,
    history: Vec<VisitStatus>,
    parties: Loaded<Vec<Party>>,
    hosts: Loaded<Vec<Person>>,
    watching: Loaded<Watching>,
    /// The host whose subscription is being changed.
    busy: Option<String>,
    /// The statistics are being paused or cleared.
    saving: bool,
    dialog: Option<Dialog>,
    toasts: Vec<Toast>,
    next: u32,
    polls: u32,
    clock: f64,
    /// A room was asked for here, so what the hub says of one is where to go.
    asked: bool,
    /// The browser is on its way to a room: what the hub still says of it is the room page's to hear.
    leaving: bool,
    /// The room this device last went to from here ([`WENT`]).
    went: Option<String>,
    /// The page is one party's, and not the landing.
    party_page: Option<party_page::Page>,
}

/// What a page leaves for the landing to say: its toast would go with its document.
const FLASH: &str = "rmhtube:flash";

/// Remembered on the way into a room. React's landing is in the same app as its room and leaves a room that it is come
/// back to from; here the way back is another document.
const WENT: &str = "rmhtube:went";

/// Events of the hub (`lib/rmhtube/events.ts`).
mod c2s {
    pub const CREATE: &str = "rmhtube:room:create";
    pub const JOIN: &str = "rmhtube:room:join";
    pub const LEAVE: &str = "rmhtube:room:leave";
    pub const BROWSE: &str = "rmhtube:room:browse";
    pub const CHECK_HISTORY: &str = "rmhtube:room:check_history";
}

#[derive(Serialize)]
struct Nothing {}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RoomId<'a> {
    room_id: &'a str,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Named {
    room_id: String,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Failed {
    code: Option<String>,
    message: Option<String>,
    room_id: Option<String>,
}

fn encode(id: &str) -> String {
    id.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                char::from(b).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

impl Stage {
    fn toast(&mut self, cx: &mut Cx<Msg>, kind: &'static str, message: String) {
        self.next += 1;
        if self.toasts.len() >= 5 {
            self.toasts.remove(0);
        }
        self.toasts.push(Toast { id: self.next, kind, message, exiting: false, action: None });
        cx.later(if kind == "error" { 6000.0 } else { 4000.0 }, Msg::Dismiss(self.next));
    }

    fn keep(&self, cx: &mut Cx<Msg>) {
        cx.store(KEY, &self.own.write());
    }

    fn browse(&self, cx: &mut Cx<Msg>) {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Ids<'a> {
            room_ids: Vec<&'a str>,
        }
        cx.emit(c2s::BROWSE, &Nothing {});
        let ids: Vec<&str> = self.own.room_history.iter().take(20).map(|r| r.room_id.as_str()).collect();
        if !ids.is_empty() {
            cx.emit(c2s::CHECK_HISTORY, &Ids { room_ids: ids });
        }
    }

    fn join(&mut self, cx: &mut Cx<Msg>, room: &str) {
        self.asked = true;
        cx.emit(c2s::JOIN, &RoomId { room_id: room });
    }

    fn connect(cx: &mut Cx<Msg>) {
        cx.join("/rmhtube-ws/", Msg::Live);
    }

    fn load_stats(cx: &mut Cx<Msg>) {
        cx.get("/api/rmhtube/stats", Msg::Stats);
    }

    fn hear(&mut self, cx: &mut Cx<Msg>, name: &str, data: &str) {
        #[derive(Deserialize)]
        struct Rooms<T> {
            #[serde(default = "Vec::new")]
            rooms: Vec<T>,
        }
        match name {
            "rmhtube:room:created" | "rmhtube:room:state_snapshot" => {
                let Some(room) = json::read::<Named>(data) else { return };
                if self.leaving {
                    return;
                }
                if !self.asked && self.went.as_deref() == Some(&room.room_id) {
                    cx.emit(c2s::LEAVE, &Nothing {});
                    cx.forget(WENT);
                    self.went = None;
                    return;
                }
                // Asked or not, the hub has this member in that room: React goes there too.
                cx.store(WENT, &room.room_id);
                self.went = Some(room.room_id.clone());
                self.leaving = true;
                self.asked = false;
                cx.go(&["/rmhtube/", &encode(&room.room_id)].concat());
            }
            "rmhtube:room:browse_result" => {
                if let Some(found) = json::read::<Rooms<PublicRoom>>(data) {
                    self.rooms = found.rooms;
                }
            }
            "rmhtube:room:history_status" => {
                if let Some(found) = json::read::<Rooms<VisitStatus>>(data) {
                    self.history = found.rooms;
                }
            }
            "rmhtube:error" => {
                let failed: Failed = json::read(data).unwrap_or_default();
                let message = failed.message.unwrap_or_else(|| "An unknown error occurred.".into());
                self.toast(cx, "error", message);
                if failed.code.as_deref() == Some("ROOM_NOT_FOUND")
                    && let Some(room) = failed.room_id
                {
                    self.own.forget_room(&room);
                    self.keep(cx);
                }
            }
            _ => {}
        }
    }

    /// The server's refusal as the reader's words, or `fallback`.
    fn refusal(answer: &Answer, fallback: &str) -> String {
        let refusal: Refusal = json::read(&answer.text).unwrap_or_default();
        match (refusal.code, refusal.error) {
            (Some(code), Some(english)) => use_t("errors").of(&code, &english).to_owned(),
            _ => fallback.to_owned(),
        }
    }

    fn save_party(&mut self, cx: &mut Cx<Msg>) {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Body<'a> {
            name: &'a str,
            #[serde(skip_serializing_if = "Option::is_none")]
            description: Option<&'a str>,
            starts_at: String,
            is_public: bool,
            max_members: u32,
            #[serde(skip_serializing_if = "Option::is_none")]
            first_video_url: Option<&'a str>,
        }
        let Some(Dialog::Schedule(form)) = &mut self.dialog else { return };
        if !form.can_save() {
            return;
        }
        let Some(starts_at) = dates::utc(&form.when) else { return };
        if let Some((room, was)) = &form.edit {
            #[derive(Serialize)]
            #[serde(rename_all = "camelCase")]
            struct Change<'a> {
                name: &'a str,
                description: &'a str,
                #[serde(skip_serializing_if = "Option::is_none")]
                starts_at: Option<&'a str>,
            }
            let change = Change {
                name: form.name.trim(),
                description: form.description.trim(),
                starts_at: Some(starts_at.as_str()).filter(|at| *at != was),
            };
            let path = ["/api/rmhtube/parties/", &encode(room)].concat();
            cx.send("PATCH", &path, Some(&change), Msg::PartySaved);
            form.saving = true;
            form.error = None;
            return;
        }
        let Some(max_members) = form.members() else { return };
        form.saving = true;
        form.error = None;
        let filled = |s: &'_ str| Some(s.trim().to_owned()).filter(|s| !s.is_empty());
        let (description, video) = (filled(&form.description), filled(&form.video));
        let body = Body {
            name: form.name.trim(),
            description: description.as_deref(),
            starts_at,
            is_public: form.public,
            max_members,
            first_video_url: video.as_deref(),
        };
        cx.send("POST", "/api/rmhtube/parties", Some(&body), Msg::PartySaved);
    }

    fn party_saved(&mut self, cx: &mut Cx<Msg>, answer: Answer) {
        let t = use_t("watch-parties");
        if answer.ok()
            && let Some(page) = &mut self.party_page
        {
            page.saved(&answer.text);
            self.dialog = None;
            self.toast(cx, "success", t.s("saved", "Party updated").into());
            return;
        }
        if let Some(saved) = answer.clone().found::<Saved>() {
            cx.store(FLASH, "scheduled");
            self.dialog = None;
            cx.go(&["/rmhtube/party/", &encode(&saved.party.room_id)].concat());
            return;
        }
        let refusal: Refusal = json::read(&answer.text).unwrap_or_default();
        let text = match (refusal.code.as_deref(), refusal.reason.as_deref()) {
            (Some("TUBE_ROOM_NAME_REMOVED" | "CONTENT_REMOVED_BY_MODERATOR"), _) => Self::refusal(&answer, ""),
            (_, Some("TOO_SOON")) => t.s("error-too-soon", "Pick a time at least 15 minutes from now.").into(),
            (_, Some("TOO_FAR")) => t.s("error-too-far", "Pick a time within the next 30 days.").into(),
            (_, Some("HOST_LIMIT")) => t.s("error-host-limit", "You already have 5 upcoming parties.").into(),
            (_, Some("DAILY_LIMIT")) => {
                t.s("error-daily-limit", "You can schedule 5 parties a day. Try again tomorrow.").into()
            }
            (_, Some("FORBIDDEN")) => t.s("error-forbidden", "Only the host can change this party.").into(),
            (_, Some("CLOSED")) => t.s("error-closed", "This party is closed.").into(),
            _ => t.s("error-generic", "Could not save the party. Try again.").into(),
        };
        if let Some(Dialog::Schedule(form)) = &mut self.dialog {
            form.saving = false;
            form.error = Some(text);
        }
    }

    fn stats_failed(&mut self, cx: &mut Cx<Msg>) {
        let text = use_t("rmhtube-stats").s("toast-error", "Could not update your statistics. Try again.");
        self.toast(cx, "error", text.into());
    }

    /// A page with nothing asked for yet.
    fn empty(start: &Start, cx: &mut Cx<Msg>, status: Status) -> Self {
        Self {
            room: None,
            kept_subtitles: start.read(room::SUBTITLE_KEY),
            kept_timed: start.read(party::SHOW_KEY),
            party_page: None,
            status,
            own: Own::read(start.read(KEY).as_deref()),
            code: String::new(),
            rooms: Vec::new(),
            history: Vec::new(),
            parties: Loaded::Waiting,
            hosts: Loaded::Waiting,
            watching: Loaded::Waiting,
            busy: None,
            saving: false,
            dialog: None,
            toasts: Vec::new(),
            next: 0,
            polls: 0,
            clock: cx.clock,
            asked: false,
            leaving: false,
            went: start.read(WENT),
        }
    }

    /// What the page before this one left to be said.
    fn flash(&mut self, start: &Start, cx: &mut Cx<Msg>) {
        let text = match start.read(FLASH).as_deref() {
            Some("scheduled") => use_t("watch-parties").s("scheduled", "Party scheduled"),
            Some("cancelled") => use_t("watch-parties").s("cancelled", "Party cancelled"),
            _ => return,
        };
        cx.forget(FLASH);
        self.toast(cx, "success", text.into());
    }
}

impl Game for Stage {
    const ID: &'static str = "rmhtube";
    const NAME: &'static str = "RMH Tube";
    type Msg = Msg;

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        let status = if start.has_hub() { Status::Connecting } else { Status::Idle };
        if let Some(code) = room::code_of(start.path()) {
            let mut stage = Self::empty(start, cx, status);
            cx.join("/rmhtube-ws/", |live| Msg::Room(Box::new(room::Msg::Live(live))));
            stage.room = Some(Box::new(room::RoomUi::new(code, &stage, cx)));
            return stage;
        }
        let mut stage = Self::empty(start, cx, status);
        stage.flash(start, cx);
        if let Some(code) = party_page::code_of(start.path()) {
            // React's party page dials no hub: no dot of one, and no strip while it is dialled.
            stage.status = Status::Idle;
            stage.party_page = Some(party_page::Page::new(code, cx));
            cx.get("/api/rmhtube/subscriptions", Msg::Hosts);
            return stage;
        }
        Self::connect(cx);
        cx.get("/api/rmhtube/parties", Msg::Parties);
        cx.get("/api/rmhtube/subscriptions", Msg::Hosts);
        Self::load_stats(cx);
        stage
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        self.clock = cx.clock;
        match msg {
            Msg::Live(Live::Connected { .. }) => {
                // A page the browser kept and brought back dials anew.
                self.status = Status::Connected;
                self.leaving = false;
                self.browse(cx);
                self.polls += 1;
                cx.later(10_000.0, Msg::Poll(self.polls));
            }
            Msg::Live(Live::Lost) => self.status = Status::Reconnecting,
            Msg::Live(Live::Event(name, data)) => self.hear(cx, &name, &data),
            Msg::Poll(n) => {
                if n == self.polls {
                    if self.status == Status::Connected {
                        self.browse(cx);
                    }
                    cx.later(10_000.0, Msg::Poll(n));
                }
            }
            Msg::Browse => self.browse(cx),
            Msg::Create => {
                self.asked = true;
                cx.emit(c2s::CREATE, &Nothing {});
            }
            Msg::Code(code) => self.code = code.to_uppercase().chars().take(6).collect(),
            Msg::SubmitJoin => {
                let code = self.code.trim().to_uppercase();
                if code.len() == 6 {
                    self.join(cx, &code);
                } else {
                    let text = use_t("c-rmhtube").s("room-code-length", "Room code must be 6 characters");
                    self.toast(cx, "warning", text.into());
                }
            }
            Msg::Join(room) => self.join(cx, &room),
            Msg::Pick(room) => {
                self.join(cx, &room);
                self.code = room;
            }
            Msg::Favorite(room) => {
                self.own.toggle_favorite(&room);
                self.keep(cx);
            }
            Msg::Dismiss(id) => {
                if let Some(toast) = self.toasts.iter_mut().find(|t| t.id == id && !t.exiting) {
                    toast.exiting = true;
                    cx.later(200.0, Msg::Gone(id));
                }
            }
            Msg::Gone(id) => self.toasts.retain(|t| t.id != id),
            Msg::LoadParties => {
                self.parties = Loaded::Waiting;
                cx.get("/api/rmhtube/parties", Msg::Parties);
            }
            Msg::Parties(answer) => self.parties = Loaded::from(answer.found::<Parties>().map(|p| p.parties)),
            Msg::LoadHosts => {
                self.hosts = Loaded::Waiting;
                cx.get("/api/rmhtube/subscriptions", Msg::Hosts);
            }
            Msg::Hosts(answer) => self.hosts = Loaded::from(answer.found::<Hosts>().map(|h| h.hosts)),
            Msg::Subscribe(host, next) => {
                if self.busy.is_none() {
                    self.busy = Some(host.clone());
                    let path = ["/api/rmhtube/subscribe/", &encode(&host)].concat();
                    cx.send(if next { "PUT" } else { "DELETE" }, &path, None::<&Nothing>, move |answer| {
                        Msg::Subscribed(Box::new((host, next, answer)))
                    });
                }
            }
            Msg::Subscribed(done) => {
                let (host, next, answer) = *done;
                self.busy = None;
                if answer.ok() {
                    let named = match &self.parties {
                        Loaded::Ready(parties) => parties.iter().find(|p| p.host.id == host).map(|p| p.host.clone()),
                        _ => None,
                    };
                    let named = named.or_else(|| self.party_page.as_ref().and_then(|p| p.host(&host).cloned()));
                    if let Loaded::Ready(hosts) = &mut self.hosts {
                        hosts.retain(|h| h.id != host);
                        if next {
                            hosts.insert(0, named.unwrap_or(Person { id: host, ..Person::default() }));
                        }
                    }
                } else {
                    let fallback =
                        use_t("tube-subscriptions").s("error-toggle", "Could not update your subscription. Try again.");
                    let text = Self::refusal(&answer, fallback);
                    self.toast(cx, "error", text);
                }
            }
            Msg::LoadStats => {
                self.watching = Loaded::Waiting;
                Self::load_stats(cx);
            }
            Msg::Stats(answer) => self.watching = Loaded::from(answer.found::<Watching>()),
            Msg::Pause(paused) => {
                #[derive(Serialize)]
                struct Body {
                    paused: bool,
                }
                self.saving = true;
                cx.send("PUT", "/api/rmhtube/stats/pause", Some(&Body { paused }), Msg::Paused);
            }
            Msg::Paused(answer) => {
                #[derive(Deserialize)]
                struct Now {
                    paused: bool,
                }
                self.saving = false;
                let t = use_t("rmhtube-stats");
                if let Some(now) = answer.found::<Now>() {
                    let text = if now.paused {
                        t.s("toast-paused", "Recording paused.")
                    } else {
                        t.s("toast-resumed", "Recording resumed.")
                    };
                    self.toast(cx, "success", text.into());
                    Self::load_stats(cx);
                } else {
                    self.stats_failed(cx);
                }
            }
            Msg::AskClear => self.dialog = Some(Dialog::ConfirmClear),
            Msg::Clear => {
                self.dialog = None;
                self.saving = true;
                cx.send("DELETE", "/api/rmhtube/stats", None::<&Nothing>, Msg::Cleared);
            }
            Msg::Cleared(answer) => {
                self.saving = false;
                if answer.ok() {
                    let text = use_t("rmhtube-stats").s("toast-cleared", "Statistics cleared.");
                    self.toast(cx, "success", text.into());
                    Self::load_stats(cx);
                } else {
                    self.stats_failed(cx);
                }
            }
            Msg::OpenSchedule => self.dialog = Some(Dialog::Schedule(Box::default())),
            Msg::Field(field, value) => {
                if let Some(Dialog::Schedule(form)) = &mut self.dialog {
                    *match field {
                        Field::Name => &mut form.name,
                        Field::Description => &mut form.description,
                        Field::When => &mut form.when,
                        Field::Max => &mut form.max,
                        Field::Video => &mut form.video,
                    } = value;
                }
            }
            Msg::TogglePublic => {
                if let Some(Dialog::Schedule(form)) = &mut self.dialog {
                    form.public = !form.public;
                }
            }
            Msg::SaveParty => self.save_party(cx),
            Msg::PartySaved(answer) => self.party_saved(cx, answer),
            Msg::PartyPage(msg) => self.party_update(msg, cx),
            Msg::Party(msg) => {
                if let Some(mut room) = self.room.take() {
                    room.games(self, msg, cx);
                    self.room = Some(room);
                }
            }
            Msg::Close => self.dialog = None,
            Msg::Room(msg) => {
                if let Some(mut room) = self.room.take() {
                    room.update(self, *msg, cx);
                    self.room = Some(room);
                }
            }
        }
    }

    fn key(&self, key: &Key) -> Option<Msg> {
        if let Some(room) = &self.room {
            return room.key(key).map(|msg| Msg::Room(Box::new(msg)));
        }
        (key.dialog && key.key == "Escape").then_some(Msg::Close)
    }

    fn view(&self) -> Html {
        if let Some(room) = &self.room {
            return parts::shell(&self.own.theme, self.status, &self.toasts, room.view(self));
        }
        let page = kit::html! {
            @match &self.party_page {
                Some(party) => (party_page::view(self, party)),
                None => (landing::view(self)),
            }
            @match &self.dialog {
                Some(Dialog::Schedule(form)) => (panels::schedule(form)),
                Some(Dialog::ConfirmClear) => (panels::confirm_clear()),
                Some(Dialog::ConfirmCancel) => (party_page::confirm_cancel()),
                Some(Dialog::Report(form)) => (form.view(|m| Msg::PartyPage(party_page::Msg::Reporting(m)), &Msg::Close)),
                None => {}
            }
        };
        parts::shell(&self.own.theme, self.status, &self.toasts, page)
    }
}
