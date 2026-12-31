//! The watch room, `/rmhtube/<code>` (`components/rmhtube/RmhTubeRoomPage.tsx` and what it uses): its state and what
//! happens to it. The screens are in the files beside this one.

mod chat;
mod controls;
mod members;
mod panels;
mod party_slot;
mod queue;
mod view;

use std::collections::BTreeMap;

use kit::{Answer, Cx, Key, Live, json, use_t};
use serde::{Deserialize, Serialize};

use super::bridge::call;
use super::{Msg as App, Stage, Status, WENT, c2s};
use crate::engine::room::{Action, apply, remove_message};
use crate::engine::sync::{self, Clock, Pending, extrapolate};
use crate::engine::tick::{Do, Input, Playing, Read, Ticker, c2s as tick_c2s};
use crate::engine::types::{Item, Mode, Queued, Room, System, VideoState, Visit};

pub use panels::{RoomForm, Toggle};
pub use queue::{Add, Gif, Playlist, Upload};

const AFK_MS: f64 = 10.0 * 60.0 * 1000.0;
const TYPING_DEBOUNCE_MS: f64 = 2_000.0;
const TYPING_TTL_MS: f64 = 3_000.0;
pub const SPEEDS: [f64; 6] = [0.5, 0.75, 1.0, 1.25, 1.5, 2.0];
pub const REACTIONS: [&str; 8] = ["😂", "🔥", "❤️", "😮", "👏", "💀", "🎉", "😢"];
pub const CHAT_REACTIONS: [&str; 6] = ["👍", "❤️", "😂", "😮", "😢", "🔥"];
pub const SUBTITLE_KEY: &str = "rmh:rmhtube:subtitles";

/// A place to type in, and what a press on it opens.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Field {
    Chat,
    BanReason,
    AddUrl,
    AddTitle,
    AddStart,
    SaveName,
    Label,
    Lang,
    Reactions,
    Password,
    MaxMembers,
    GifQuery,
    EmojiQuery,
    PlaylistName,
    ReportDetails,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Tab {
    Queue,
    Chat,
    Members,
}

/// What is open above the room. One at a time, as they cover it.
pub enum Sheet {
    Shortcuts,
    BanList,
    Invite { expiry: String, uses: u32, copied: bool },
    Settings(Box<RoomForm>),
    Add(Box<Add>),
    Save(Box<queue::Save>),
    Subtitles(Box<Upload>),
    AddTo(Box<queue::AddTo>),
    Ban { user: String, name: String, reason: String },
    Report { kind: &'static str, id: String, reason: String, details: String, sending: bool },
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Peer {
    #[serde(rename = "userName")]
    pub name: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Waiting {
    pub peers: Vec<Peer>,
    pub kick_at: f64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Added {
    pub added: i64,
    pub total: i64,
    pub skipped: i64,
    pub full: bool,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Slow {
    pub cooldown_ms: f64,
    pub auto_engaged: bool,
    pub blocked_until: f64,
    pub new_account: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Cue {
    pub start: f64,
    pub end: f64,
    pub text: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Bucket {
    pub b: f64,
    pub n: f64,
}

/// What the element says (`shim.read()`).
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Element {
    mounted: bool,
    position: f64,
    paused: bool,
    ended: bool,
    ready_state: f64,
    rate: f64,
    seekable_start: Option<f64>,
    seekable_end: Option<f64>,
    duration: Option<f64>,
    infinite: bool,
    buffered_end: Option<f64>,
    volume: f64,
    muted: bool,
    captions: Option<bool>,
    loaded: bool,
    finished: bool,
    refused: bool,
    hidden: bool,
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    #[serde(skip)]
    Live(Live),
    /// What the page's own side says.
    Port(String),
    /// Four times a second.
    Tick,
    /// One of a burst of clock pings.
    Ping,
    /// The next burst.
    Clock,
    Leave,
    CopyCode,
    #[serde(skip)]
    Copied(bool),
    Field(Field, String),
    Open(Panel),
    Close,
    Tab(Tab),
    Sidebar,
    PlayPause,
    Jump(f64),
    /// The seek bar while it is held, and where it is let go.
    Drag(String),
    Seek(String),
    Skip,
    Control,
    VoteSkip,
    Mute,
    Volume(String),
    Captions,
    SpeedMenu,
    Speed(f64),
    Pip,
    Fullscreen,
    SyncPanel,
    Resync,
    Gesture,
    React(String),
    ReactionGone(u32),
    Loop,
    Shuffle,
    Remove(String),
    PlayItem(String),
    Vote(String),
    History,
    ReAdd(String),
    Queue(queue::Act),
    Chat(chat::Act),
    Members(members::Act),
    Settings(panels::Act),
    TypingGone(String, u32),
    NoticeGone(u32),
    Heat(String),
    #[serde(skip)]
    HeatFound(Box<(String, Answer)>),
    #[serde(skip)]
    Cues(Box<(String, Answer)>),
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum Panel {
    Shortcuts,
    BanList,
    Invite,
    Settings,
    Report,
}

fn app(msg: Msg) -> App {
    App::Room(Box::new(msg))
}

/// `data-do` for a message of the room.
pub fn act(msg: Msg) -> String {
    kit::act(&app(msg))
}

pub fn later(cx: &mut Cx<App>, ms: f64, msg: Msg) {
    cx.later(ms, app(msg));
}

#[derive(Serialize)]
pub struct Nothing {}

pub struct RoomUi {
    pub code: String,
    pub room: Option<Room>,
    last_seq: f64,
    pub system: Vec<System>,
    pending: Option<Pending>,
    pub clock: Clock,
    pings: u32,
    pub ticker: Ticker,
    /// The item the ticker is on.
    playing: Playing,
    /// What the player was given, and as which kind.
    mounted: Option<(String, &'static str)>,
    element_loaded: bool,
    pub waiting: Option<Waiting>,
    pub added: Option<(u32, Added)>,
    pub slow: Slow,
    pub subtitle_label: Option<String>,
    pub subtitle_size: String,
    /// The track whose cues these are, and they.
    cues: Option<(String, Vec<Cue>)>,
    pub cue: Option<String>,
    pub heat: Vec<Bucket>,
    heat_of: String,
    pub wide: bool,
    pub tab: Tab,
    pub sidebar: bool,
    pub sheet: Option<Sheet>,
    pub speed_menu: bool,
    pub sync_panel: bool,
    pub history: bool,
    pub drag: Option<f64>,
    pub fullscreen: bool,
    pub pip_supported: bool,
    pub origin: String,
    pub floating: Vec<(u32, String, f64)>,
    pub chat: chat::State,
    /// The watch-party games (`party.rs`).
    pub party: super::party::Party,
    pub members: members::State,
    typing: BTreeMap<String, u32>,
    pub toured: u32,
    next: u32,
    told_at: f64,
    active_at: f64,
    remembered: bool,
    /// The captions switch as the element was last told.
    captions_told: Option<bool>,
    volume_told: (f64, bool),
}

/// The player `react-player` would pick for this address.
pub fn kind(url: &str) -> &'static str {
    let lower = url.to_ascii_lowercase();
    let ends = |ext: &str| {
        lower.match_indices(ext).any(|(at, _)| matches!(lower[at + ext.len()..].chars().next(), None | Some('?')))
    };
    let parsed = crate::engine::media::Url::parse(url);
    let site = parsed.as_ref().map_or("", |u| u.site());
    if ends(".m3u8") {
        "hls"
    } else if ends(".mpd") {
        "dash"
    } else if matches!(site, "youtube.com" | "m.youtube.com" | "music.youtube.com" | "youtube-nocookie.com" | "youtu.be")
    {
        "youtube"
    } else if matches!(site, "vimeo.com" | "player.vimeo.com") {
        "vimeo"
    } else if site.ends_with("twitch.tv") {
        "twitch"
    } else {
        "video"
    }
}

/// A code as it stands in the address.
pub fn code_of(path: &str) -> Option<String> {
    let code = path.strip_prefix("/rmhtube/")?;
    (!code.is_empty() && !code.contains('/')).then(|| crate::engine::media::decode(code))
}

impl RoomUi {
    pub fn new(code: String, app_: &Stage, cx: &mut Cx<App>) -> Self {
        #[derive(Deserialize)]
        struct Prefs {
            #[serde(default)]
            data: Option<Kept>,
        }
        #[derive(Deserialize, Default)]
        struct Kept {
            label: Option<String>,
            size: Option<String>,
        }
        let prefs: Kept =
            app_.kept_subtitles.as_deref().and_then(json::read::<Prefs>).and_then(|p| p.data).unwrap_or_default();
        #[derive(Deserialize, Default)]
        #[serde(default)]
        struct Page {
            wide: bool,
            pip: bool,
            origin: String,
        }
        let started = call("start", &[]);
        let page: Page = json::read(&started).unwrap_or(Page { wide: true, pip: false, origin: String::new() });
        later(cx, sync::SYNC_TICK_INTERVAL_MS, Msg::Tick);
        Self {
            code,
            room: None,
            last_seq: -1.0,
            system: Vec::new(),
            pending: None,
            clock: Clock::default(),
            pings: 0,
            ticker: Ticker::default(),
            playing: Playing::default(),
            mounted: None,
            element_loaded: false,
            waiting: None,
            added: None,
            slow: Slow::default(),
            subtitle_label: prefs.label,
            subtitle_size: prefs.size.filter(|s| s == "small" || s == "large").unwrap_or_else(|| "medium".into()),
            cues: None,
            cue: None,
            heat: Vec::new(),
            heat_of: String::new(),
            wide: page.wide,
            tab: Tab::Chat,
            sidebar: true,
            sheet: None,
            speed_menu: false,
            sync_panel: false,
            history: false,
            drag: None,
            fullscreen: false,
            pip_supported: page.pip,
            origin: page.origin,
            floating: Vec::new(),
            chat: chat::State::default(),
            party: super::party::Party::new(app_.kept_timed.as_deref()),
            members: members::State::default(),
            typing: BTreeMap::new(),
            toured: 0,
            next: 0,
            told_at: 0.0,
            active_at: cx.clock,
            remembered: false,
            captions_told: None,
            volume_told: (-1.0, false),
        }
    }

    pub fn number(&mut self) -> u32 {
        self.next += 1;
        self.next
    }

    pub fn server_now(&self, now: f64) -> f64 {
        self.clock.now(now)
    }

    /// Where the room's playhead is.
    pub fn position(&self, now: f64) -> f64 {
        self.room.as_ref().map_or(0.0, |r| extrapolate(&r.video_state, self.server_now(now)))
    }

    /// The optimistic anchor of the leader (`setVideoState`).
    pub fn set_video_state(&mut self, state: VideoState, now: f64) {
        let Some(room) = &mut self.room else { return };
        if state.rev > room.video_state.rev {
            let base = self.pending.map_or(room.video_state.rev, |p| p.base_rev);
            self.pending = Some(Pending { base_rev: base, at: now });
        }
        room.video_state = state;
    }

    /// `addSystemMessage`.
    fn say(&mut self, app_: &Stage, event: &str, content: String, queued: Option<Queued>, now: f64) {
        if !app_.own.show_system_messages {
            return;
        }
        let id = format!("sys-{}", self.number());
        if self.system.len() > 100 {
            self.system.remove(0);
        }
        self.system.push(System { id, event: event.into(), content, created_at: now, playlist_queued: queued });
    }

    /// The hub's `leaveRoom` on this side.
    fn drop_room(&mut self, cx: &mut Cx<App>) {
        self.unmount(cx);
        self.room = None;
        self.last_seq = -1.0;
        self.system.clear();
        self.waiting = None;
    }

    fn away_home(&mut self, app_: &mut Stage, cx: &mut Cx<App>) {
        self.drop_room(cx);
        app_.leaving = true;
        cx.forget(WENT);
        cx.go("/rmhtube");
    }

    fn unmount(&mut self, cx: &mut Cx<App>) {
        let mut out = Vec::new();
        self.ticker.release(&mut out);
        self.carry(out, cx);
        self.mounted = None;
        self.element_loaded = false;
        self.ticker.stats.role = None;
    }

    fn act_on(name: &str, value: f64) {
        call("act", &[name, &value.to_string()]);
    }

    /// Does what the ticker decided.
    fn carry(&mut self, out: Vec<Do>, cx: &mut Cx<App>) {
        for what in out {
            match what {
                Do::Seek(to) => Self::act_on("seek", to),
                Do::Rate(rate) => Self::act_on("rate", rate),
                Do::Play => Self::act_on("play", 0.0),
                Do::Pause => Self::act_on("pause", 0.0),
                Do::Emit(name, data) => cx.emit(name, &data),
                Do::Anchor(state) => self.set_video_state(state, cx.clock),
                // A toast of its own kind is raised by the caller.
                Do::Told => {}
            }
        }
    }

    fn element(&self) -> Element {
        json::read(&call("read", &[])).unwrap_or_default()
    }

    /// One tick of the player: what it says goes to the ticker, and what that decides goes back.
    fn tick(&mut self, app_: &mut Stage, cx: &mut Cx<App>, out_of_band: bool) {
        if self.mounted.is_none() {
            return;
        }
        let element = self.element();
        if !element.mounted {
            return;
        }
        if element.refused {
            self.ticker.refused();
        }
        self.element_loaded |= element.loaded;
        self.follow_volume(app_, &element, cx);
        self.fullscreen = call("fullscreen", &[]) == "1";
        let ms = (element.position * 1000.0).round();
        self.cue = self.cues.as_ref().and_then(|(_, cues)| cue_at(cues, ms));
        let Some(room) = &self.room else { return };
        let read = Read {
            sample: sync::Sample {
                position: element.position,
                paused: element.paused,
                ended: element.ended,
                ready: element.ready_state >= 1.0,
                buffering: element.ready_state == 2.0,
                rate: sync::rate_or_one(element.rate),
                seekable_end: element.seekable_end,
                seekable_start: element.seekable_start,
            },
            duration: if element.infinite { -1.0 } else { element.duration.unwrap_or(0.0) },
            buffer_ahead: element.buffered_end.map(|end| (end - element.position).max(0.0)),
        };
        let leader = room.is_leader();
        let state = room.video_state.clone();
        let item = self.playing.clone();
        let out = self.ticker.tick(&Input {
            item: &item,
            state: &state,
            read,
            leader,
            hidden: element.hidden,
            clock_synced: self.clock.synced,
            now: cx.clock,
            server_now: self.server_now(cx.clock),
            out_of_band,
        });
        let told = out.contains(&Do::Told);
        self.carry(out, cx);
        if told && cx.clock - self.told_at >= 4_000.0 {
            self.told_at = cx.clock;
            let text = use_t("c-rmhtube").s("only-leader-can-control", "Only the leader can control playback");
            app_.toast(cx, "info", text.into());
        }
        if element.finished {
            self.ended(cx);
        }
    }

    /// The element's own volume and captions controls change the reader's settings, and theirs the element.
    fn follow_volume(&mut self, app_: &mut Stage, element: &Element, cx: &mut Cx<App>) {
        if !self.element_loaded {
            return;
        }
        let own = (app_.own.master_volume, app_.own.muted);
        if own != self.volume_told {
            self.volume_told = own;
            call("act", &["volume", &own.0.to_string()]);
            call("act", &["muted", if own.1 { "1" } else { "0" }]);
        } else if (element.volume - own.0).abs() >= 0.01 || element.muted != own.1 {
            app_.own.master_volume = element.volume;
            app_.own.muted = element.muted;
            self.volume_told = (element.volume, element.muted);
            app_.keep(cx);
        }
        let want = app_.own.captions_enabled;
        match (element.captions, self.captions_told) {
            (Some(_), told) if told != Some(want) => {
                self.captions_told = Some(want);
                call("act", &["captions", if want { "1" } else { "0" }]);
            }
            (Some(shown), _) if shown != want => {
                app_.own.captions_enabled = shown;
                self.captions_told = Some(shown);
                app_.keep(cx);
            }
            _ => {}
        }
    }

    /// The video came to its end: the leader asks for the next, naming the one that ended.
    fn ended(&mut self, cx: &mut Cx<App>) {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Skip<'a> {
            item_id: &'a str,
        }
        if let Some(room) = &self.room
            && room.is_leader()
            && let Some(item) = &room.current_item
        {
            cx.emit("rmhtube:queue:skip", &Skip { item_id: &item.id });
        }
    }

    /// After anything that may have changed the room: the player, the subtitles, the media keys.
    fn sync_to_room(&mut self, app_: &mut Stage, cx: &mut Cx<App>, before: (Option<String>, bool, f64, f64)) {
        let Some(room) = &self.room else { return };
        self.party.follow(cx, room);
        let item = room.current_item.clone();
        let (leader, rate, rev) = (room.is_leader(), room.video_state.playback_rate, room.video_state.rev);
        let id = item.as_ref().map(|i| i.id.clone());
        if leader != before.1 {
            self.ticker.leadership(leader, cx.clock);
        }
        if rate != before.2 {
            self.ticker.room_rate(rate, cx.clock);
            Self::act_on("rate", rate);
        }
        if id != before.0 {
            let mut out = Vec::new();
            self.ticker.item(&mut out);
            self.carry(out, cx);
            self.element_loaded = false;
            self.captions_told = None;
            self.volume_told = (-1.0, false);
            self.drag = None;
            self.heat.clear();
        }
        self.playing = item.as_ref().map_or_else(Playing::default, |i| Playing {
            id: i.id.clone(),
            media_type: i.media_type.clone(),
            live: i.live,
        });
        let mounted = item.as_ref().map(|i| {
            let url = crate::engine::media::playable(&i.url);
            let kind = kind(&url);
            (url, kind)
        });
        if mounted != self.mounted {
            self.mounted = mounted;
            self.element_loaded = false;
        }
        if let Some(item) = &item
            && self.heat_of != item.url
        {
            self.heat_of.clone_from(&item.url);
            self.heat.clear();
            later(cx, 1500.0, Msg::Heat(item.url.clone()));
        }
        self.load_cues(cx);
        let title = item.as_ref().map(|i| i.title.clone()).unwrap_or_default();
        let art = item.as_ref().and_then(|i| i.thumbnail_url.clone()).unwrap_or_default();
        let name = self.room.as_ref().and_then(|r| r.name.clone()).unwrap_or_default();
        call("media", &[&title, &name, &art, if leader { "1" } else { "0" }]);
        if rev != before.3 {
            self.tick(app_, cx, true);
        }
    }

    fn seen_room(&self) -> (Option<String>, bool, f64, f64) {
        self.room.as_ref().map_or((None, false, 1.0, -1.0), |r| {
            (
                r.current_item.as_ref().map(|i| i.id.clone()),
                r.is_leader(),
                r.video_state.playback_rate,
                r.video_state.rev,
            )
        })
    }

    /// The viewer's chosen track of the item playing.
    pub fn track(&self) -> Option<&crate::engine::types::Label> {
        let room = self.room.as_ref()?;
        let item = room.current_item.as_ref()?;
        if item.live || room.video_state.mode == Mode::Live {
            return None;
        }
        let want = self.subtitle_label.as_ref()?.to_lowercase();
        item.subtitles.as_ref()?.iter().find(|t| t.label.to_lowercase() == want)
    }

    fn load_cues(&mut self, cx: &mut Cx<App>) {
        let Some(track) = self.track().map(|t| t.id.clone()) else {
            self.cues = None;
            self.cue = None;
            return;
        };
        if self.cues.as_ref().is_some_and(|(id, _)| *id == track) {
            return;
        }
        let Some(room) = &self.room else { return };
        let Some(item) = &room.current_item else { return };
        let path = format!(
            "/api/rmhtube/rooms/{}/items/{}/subtitles/{}",
            super::encode(&room.room_id),
            super::encode(&item.id),
            super::encode(&track)
        );
        self.cues = Some((track.clone(), Vec::new()));
        cx.get(&path, move |answer| app(Msg::Cues(Box::new((track, answer)))));
    }

    fn burst(&mut self, cx: &mut Cx<App>) {
        self.clock.burst();
        self.pings = sync::CLOCK_SAMPLES;
        for i in 0..sync::CLOCK_SAMPLES {
            later(cx, f64::from(i) * 120.0, Msg::Ping);
        }
    }

    fn join(&self, cx: &mut Cx<App>) {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Join<'a> {
            room_id: &'a str,
        }
        cx.emit(c2s::JOIN, &Join { room_id: &self.code });
    }

    fn hear(&mut self, app_: &mut Stage, cx: &mut Cx<App>, name: &str, data: &str) {
        let now = cx.clock;
        let before = self.seen_room();
        match name {
            "rmhtube:room:state_snapshot" => {
                let Some(room) = json::read::<Room>(data) else { return };
                self.last_seq = room.seq;
                self.pending = None;
                self.system.clear();
                let first = self.room.as_ref().is_none_or(|r| r.room_id != room.room_id);
                self.room = Some(room);
                chat::unresolved(self, cx);
                if first {
                    cx.store(WENT, &self.code);
                    self.remember(app_, cx);
                }
            }
            "rmhtube:room:action" => {
                let Some(action) = json::read::<Action>(data) else { return };
                if action.seq <= self.last_seq {
                    return;
                }
                self.last_seq = action.seq;
                let mut said = None;
                if let Some(room) = &mut self.room {
                    said = apply(room, &action, now);
                }
                if action.kind == "CHAT_MESSAGE" {
                    chat::unresolved(self, cx);
                }
                if let Some(said) = said {
                    if let Some(who) = &said.asked {
                        app_.toast(cx, "info", format!("{who} asked for control — give it from the member list"));
                    }
                    self.say(app_, &said.event, said.content, said.queued, now);
                }
            }
            "rmhtube:sync:state" => {
                let Some(next) = json::read::<VideoState>(data) else { return };
                let Some(room) = &mut self.room else { return };
                if !sync::accept(&room.video_state, &next, self.pending, now) {
                    return;
                }
                if self.pending.is_some_and(|p| next.rev >= p.base_rev) {
                    self.pending = None;
                }
                room.video_state = next;
            }
            "rmhtube:sync:pong" => {
                #[derive(Deserialize)]
                #[serde(rename_all = "camelCase")]
                struct Pong {
                    client_time: f64,
                    server_time: f64,
                }
                if let Some(p) = json::read::<Pong>(data) {
                    self.clock.pong(p.client_time, p.server_time, now);
                }
            }
            "rmhtube:queue:playlist_result" => {
                if let Some(added) = json::read::<Added>(data) {
                    let id = self.number();
                    self.added = Some((id, added));
                    later(cx, 8000.0, Msg::NoticeGone(id));
                }
            }
            "rmhtube:peers:waiting" => {
                self.waiting = json::read::<Waiting>(data).filter(|w| !w.peers.is_empty());
            }
            "rmhtube:chat:removed" => {
                #[derive(Deserialize)]
                #[serde(rename_all = "camelCase")]
                struct Removed {
                    message_id: String,
                }
                if let (Some(r), Some(room)) = (json::read::<Removed>(data), &mut self.room) {
                    remove_message(room, &r.message_id);
                }
            }
            "rmhtube:chat:typing_indicator" => {
                #[derive(Deserialize)]
                #[serde(rename_all = "camelCase")]
                struct Typing {
                    user_id: String,
                }
                let Some(typing) = json::read::<Typing>(data) else { return };
                let Some(room) = &mut self.room else { return };
                if !room.typing_users.contains(&typing.user_id) {
                    room.typing_users.push(typing.user_id.clone());
                }
                let n = self.number();
                self.typing.insert(typing.user_id.clone(), n);
                later(cx, TYPING_TTL_MS, Msg::TypingGone(typing.user_id, n));
            }
            "rmhtube:room:invite_created" => {
                #[derive(Deserialize)]
                struct Invite {
                    code: String,
                }
                if let Some(invite) = json::read::<Invite>(data) {
                    app_.toast(cx, "success", format!("Invite created: {}", invite.code));
                }
            }
            "rmhtube:queue:updated" => {
                #[derive(Deserialize)]
                struct Queue {
                    queue: Vec<Item>,
                }
                if let (Some(q), Some(room)) = (json::read::<Queue>(data), &mut self.room) {
                    room.queue = q.queue;
                }
            }
            "rmhtube:reaction:broadcast" => {
                #[derive(Deserialize)]
                struct Reaction {
                    emoji: String,
                }
                if let Some(r) = json::read::<Reaction>(data) {
                    self.float(cx, r.emoji);
                }
            }
            "safety:slowmode:tube:state" => {
                if let Some(s) = json::read::<Slow>(data) {
                    self.slow.cooldown_ms = s.cooldown_ms;
                    self.slow.auto_engaged = s.auto_engaged;
                }
            }
            "safety:slowmode:tube:rejected" => {
                #[derive(Deserialize)]
                #[serde(rename_all = "camelCase")]
                struct Rejected {
                    reason: String,
                    #[serde(default)]
                    retry_in_ms: f64,
                }
                if let Some(r) = json::read::<Rejected>(data) {
                    let cooldown = r.reason == "cooldown";
                    self.slow.blocked_until = if cooldown { now + r.retry_in_ms } else { 0.0 };
                    self.slow.new_account = r.reason == "new-account";
                }
            }
            "rmhtube:error" => {
                #[derive(Default, Deserialize)]
                #[serde(rename_all = "camelCase", default)]
                struct Failed {
                    code: Option<String>,
                    message: Option<String>,
                    room_id: Option<String>,
                }
                let failed: Failed = json::read(data).unwrap_or_default();
                let message = failed.message.unwrap_or_else(|| "An unknown error occurred.".into());
                app_.toast(cx, "error", message);
                if failed.code.as_deref() == Some("ROOM_NOT_FOUND")
                    && let Some(room) = failed.room_id
                {
                    app_.own.forget_room(&room);
                    app_.keep(cx);
                }
            }
            "rmhtube:room:not_in_room" => {
                if self.room.is_some() {
                    self.drop_room(cx);
                }
            }
            "rmhtube:party:state" => {
                if let Some((kind, text)) = self.party.heard(data) {
                    app_.toast(cx, kind, text);
                }
            }
            "rmhtube:room:kicked" => {
                app_.toast(cx, "warning", "You were kicked from the room.".into());
                self.away_home(app_, cx);
            }
            "rmhtube:room:disbanded" => {
                app_.toast(cx, "info", "The room was closed.".into());
                self.away_home(app_, cx);
            }
            "rmhtube:room:closed" => {
                // Only a moderator closes a room from outside; an unnamed reason is one too.
                if !data.contains("\"reason\":") || data.contains("\"moderator\"") {
                    let text = use_t("tube-room-reports")
                        .s("room-closed-moderator", "This room was closed by a moderator");
                    app_.toast(cx, "warning", text.into());
                }
                self.away_home(app_, cx);
            }
            _ => {}
        }
        self.sync_to_room(app_, cx, before);
    }

    /// `addRoomToHistory`, once the room is first known.
    fn remember(&mut self, app_: &mut Stage, cx: &mut Cx<App>) {
        let Some(room) = &self.room else { return };
        if self.remembered {
            return;
        }
        self.remembered = true;
        let host = room.members.iter().find(|m| m.user_id == room.host_user_id);
        let visit = Visit {
            room_id: room.room_id.clone(),
            room_name: room.name.clone(),
            host_name: host.map_or_else(|| "Unknown".into(), |m| m.user_name.clone()),
            last_visited: cx.clock,
            video_count: room.queue.len() as u32,
        };
        app_.own.room_history.retain(|r| r.room_id != visit.room_id);
        app_.own.room_history.insert(0, visit);
        app_.own.room_history.truncate(20);
        app_.keep(cx);
    }

    fn float(&mut self, cx: &mut Cx<App>, emoji: String) {
        let id = self.number();
        let x = 10.0 + cx.random() * 80.0;
        if self.floating.len() > 20 {
            self.floating.remove(0);
        }
        self.floating.push((id, emoji, x));
        later(cx, 2000.0, Msg::ReactionGone(id));
    }

    fn status(&self) -> Option<&str> {
        Some(&self.room.as_ref()?.me()?.status)
    }

    pub fn set_status(cx: &mut Cx<App>, status: &str) {
        #[derive(Serialize)]
        struct Status<'a> {
            status: &'a str,
        }
        cx.emit("rmhtube:room:set_status", &Status { status });
    }

    /// Something was done with the mouse, the keyboard or a finger.
    fn active(&mut self, cx: &mut Cx<App>) {
        self.active_at = cx.clock;
        if self.status() == Some("afk") {
            Self::set_status(cx, "watching");
        }
    }

    fn port(&mut self, app_: &mut Stage, cx: &mut Cx<App>, message: &str) {
        let (kind, rest) = message.split_once('|').unwrap_or((message, ""));
        match kind {
            "activity" => self.active(cx),
            "wide" => self.wide = rest == "1",
            "outside" => self.outside(rest),
            "escape" => self.sync_panel = false,
            "context" => self.chat.context(rest),
            "pinned" => self.chat.scrolled_up = rest == "0",
            "caret" => self.chat.caret = rest.parse().unwrap_or(0),
            "shortcut" => self.shortcut(app_, cx, rest),
            "visible" => {
                self.burst(cx);
                let leader = self.room.as_ref().is_some_and(Room::is_leader);
                let mut out = Vec::new();
                self.ticker.seen(leader, &mut out);
                self.carry(out, cx);
            }
            "media" => self.media_key(cx, rest),
            "links" => queue::update(self, app_, cx, queue::Act::Paste(rest.into())),
            "broken" => chat::update(self, cx, chat::Act::ImageFailed(rest.into())),
            "cues" => queue::cues(self, rest),
            _ => {}
        }
    }

    /// The lock screen's and the headset's buttons: the leader's alone are bound.
    fn media_key(&mut self, cx: &mut Cx<App>, what: &str) {
        let (what, value) = what.split_once('|').unwrap_or((what, ""));
        let value: f64 = value.parse().unwrap_or(0.0);
        if !self.room.as_ref().is_some_and(Room::is_leader) {
            return;
        }
        match what {
            "play" => cx.emit(tick_c2s::PLAY, &Nothing {}),
            "pause" => cx.emit(tick_c2s::PAUSE, &Nothing {}),
            "seekto" => self.emit_seek(cx, value),
            "seekby" => {
                let to = (self.position(cx.clock) + value).max(0.0);
                self.emit_seek(cx, to);
            }
            "next" => cx.emit("rmhtube:queue:skip", &Nothing {}),
            _ => {}
        }
    }

    fn emit_seek(&self, cx: &mut Cx<App>, time: f64) {
        #[derive(Serialize)]
        struct Time {
            time: f64,
        }
        cx.emit(tick_c2s::SEEK, &Time { time });
    }

    /// `seekRoom`: applied here at once.
    fn seek_room(&mut self, app_: &mut Stage, cx: &mut Cx<App>, time: f64) {
        let Some(room) = &self.room else { return };
        let to = time.max(0.0);
        let state = VideoState {
            current_time: to,
            updated_at: self.server_now(cx.clock),
            stalled: false,
            rev: room.video_state.rev + 1.0,
            ..room.video_state.clone()
        };
        self.set_video_state(state, cx.clock);
        self.emit_seek(cx, to);
        self.tick(app_, cx, true);
    }

    fn outside(&mut self, what: &str) {
        match what {
            "speed" => self.speed_menu = false,
            "sync" => self.sync_panel = false,
            "status" => self.members.menu = false,
            "context" => self.chat.menu = None,
            "react" => self.chat.picker = None,
            "emoji" => self.chat.emoji = None,
            _ => {}
        }
    }

    /// The keys of `SHORTCUTS`.
    fn shortcut(&mut self, app_: &mut Stage, cx: &mut Cx<App>, code: &str) {
        let leader = self.room.as_ref().is_some_and(Room::is_leader);
        match code {
            "Space" if leader => {
                let playing = self.room.as_ref().is_some_and(|r| r.video_state.playing);
                cx.emit(if playing { tick_c2s::PAUSE } else { tick_c2s::PLAY }, &Nothing {});
            }
            "ArrowLeft" if leader => {
                let to = (self.position(cx.clock) - 10.0).max(0.0);
                self.emit_seek(cx, to);
            }
            "ArrowRight" if leader => {
                let to = self.position(cx.clock) + 10.0;
                self.emit_seek(cx, to);
            }
            "ArrowUp" => {
                app_.own.master_volume = (app_.own.master_volume + 0.1).min(1.0);
                app_.own.muted = false;
                app_.keep(cx);
            }
            "ArrowDown" => {
                app_.own.master_volume = (app_.own.master_volume - 0.1).max(0.0);
                app_.keep(cx);
            }
            "KeyM" => {
                app_.own.muted = !app_.own.muted;
                app_.keep(cx);
            }
            "KeyF" => drop(call("act", &["fullscreen", "0"])),
            "KeyT" => {
                app_.own.theater_mode = !app_.own.theater_mode;
                app_.keep(cx);
            }
            "KeyC" => {
                app_.own.captions_enabled = !app_.own.captions_enabled;
                app_.keep(cx);
            }
            "KeyN" if leader => cx.emit("rmhtube:queue:skip", &Nothing {}),
            "KeyP" => self.pip(),
            "Slash" => {
                self.sheet = match self.sheet {
                    Some(Sheet::Shortcuts) => None,
                    _ => Some(Sheet::Shortcuts),
                };
            }
            _ => {}
        }
    }

    fn pip(&self) {
        call("act", &["pip", "0"]);
    }

    pub fn update(&mut self, app_: &mut Stage, msg: Msg, cx: &mut Cx<App>) {
        let t = use_t("c-rmhtube");
        match msg {
            Msg::Live(Live::Connected { .. }) => {
                app_.status = Status::Connected;
                // Membership is by socket, and this is a new one.
                self.join(cx);
                self.clock = Clock::default();
                self.slow = Slow::default();
                self.burst(cx);
                later(cx, sync::CLOCK_INTERVAL_MS, Msg::Clock);
            }
            Msg::Live(Live::Lost) => {
                app_.status = Status::Reconnecting;
                self.waiting = None;
            }
            Msg::Live(Live::Event(name, data)) => self.hear(app_, cx, &name, &data),
            Msg::Port(message) => {
                let before = self.seen_room();
                self.port(app_, cx, &message);
                self.sync_to_room(app_, cx, before);
            }
            Msg::Tick => {
                later(cx, sync::SYNC_TICK_INTERVAL_MS, Msg::Tick);
                self.tick(app_, cx, false);
                if cx.clock - self.active_at >= AFK_MS && self.status() == Some("watching") {
                    self.active_at = cx.clock;
                    Self::set_status(cx, "afk");
                }
            }
            Msg::Ping => {
                #[derive(Serialize)]
                #[serde(rename_all = "camelCase")]
                struct Ping {
                    client_time: f64,
                }
                if app_.status == Status::Connected {
                    cx.emit("rmhtube:sync:ping", &Ping { client_time: cx.clock });
                }
            }
            Msg::Clock => {
                if app_.status == Status::Connected {
                    self.burst(cx);
                    later(cx, sync::CLOCK_INTERVAL_MS, Msg::Clock);
                }
            }
            Msg::Leave => {
                cx.emit(c2s::LEAVE, &Nothing {});
                self.away_home(app_, cx);
            }
            Msg::CopyCode => {
                let link = format!("{}/rmhtube/{}", self.origin, self.code);
                cx.copy(&link, |done| app(Msg::Copied(done)));
            }
            Msg::Copied(true) => app_.toast(cx, "success", t.s("invite-link-copied", "Invite link copied!").into()),
            Msg::Copied(false) => app_.toast(cx, "error", t.s("failed-to-copy", "Failed to copy").into()),
            Msg::Open(panel) => self.open(panel),
            Msg::Close => self.sheet = None,
            Msg::Field(field, value) => self.field(app_, cx, field, value),
            Msg::Tab(tab) => self.tab = tab,
            Msg::Sidebar => self.sidebar = !self.sidebar,
            Msg::PlayPause => self.play_pause(app_, cx),
            Msg::Jump(delta) => {
                if self.room.as_ref().is_some_and(Room::is_leader) {
                    let to = self.position(cx.clock) + delta;
                    self.seek_room(app_, cx, to);
                }
            }
            Msg::Drag(value) => self.drag = value.parse().ok(),
            Msg::Seek(value) => {
                self.drag = None;
                if let Ok(to) = value.parse() {
                    self.seek_room(app_, cx, to);
                }
            }
            Msg::Skip => {
                if self.room.as_ref().is_some_and(Room::is_leader) {
                    cx.emit("rmhtube:queue:skip", &Nothing {});
                } else {
                    app_.toast(cx, "info", t.s("only-leader-skip", "Only the leader can skip").into());
                }
            }
            Msg::Control => self.control(app_, cx),
            Msg::VoteSkip => cx.emit("rmhtube:queue:vote_skip", &Nothing {}),
            Msg::Mute => {
                app_.own.muted = !app_.own.muted;
                app_.keep(cx);
            }
            Msg::Volume(value) => {
                if let Ok(volume) = value.parse::<f64>() {
                    app_.own.master_volume = volume;
                    app_.own.muted = volume == 0.0;
                    app_.keep(cx);
                }
            }
            Msg::Captions => {
                app_.own.captions_enabled = !app_.own.captions_enabled;
                app_.keep(cx);
            }
            Msg::SpeedMenu => self.speed_menu = !self.speed_menu,
            Msg::Speed(speed) => {
                if self.room.as_ref().is_some_and(Room::is_leader) {
                    #[derive(Serialize)]
                    struct Speed {
                        speed: f64,
                    }
                    cx.emit(tick_c2s::SPEED, &Speed { speed });
                    self.speed_menu = false;
                } else {
                    app_.toast(cx, "info", t.s("only-leader-speed", "Only the leader can change speed").into());
                }
            }
            Msg::Pip => self.pip(),
            Msg::Fullscreen => drop(call("act", &["fullscreen", "0"])),
            Msg::SyncPanel => self.sync_panel = !self.sync_panel,
            Msg::Resync => {
                self.sync_panel = false;
                let (leader, live) = self
                    .room
                    .as_ref()
                    .map_or((false, false), |r| (r.is_leader(), r.video_state.mode == Mode::Live));
                let mut out = Vec::new();
                self.ticker.resync(leader, live, &mut out);
                self.carry(out, cx);
            }
            Msg::Gesture => {
                let mut out = Vec::new();
                self.ticker.tapped(&mut out);
                self.carry(out, cx);
            }
            Msg::React(emoji) => {
                #[derive(Serialize)]
                struct Emoji<'a> {
                    emoji: &'a str,
                }
                cx.emit("rmhtube:reaction:send", &Emoji { emoji: &emoji });
                self.float(cx, emoji);
            }
            Msg::ReactionGone(id) => self.floating.retain(|r| r.0 != id),
            Msg::Loop => {
                if let Some(room) = &self.room {
                    #[derive(Serialize)]
                    struct Update {
                        settings: LoopQueue,
                    }
                    #[derive(Serialize)]
                    #[serde(rename_all = "camelCase")]
                    struct LoopQueue {
                        loop_queue: bool,
                    }
                    let settings = LoopQueue { loop_queue: !room.settings.loop_queue };
                    cx.emit("rmhtube:room:update_settings", &Update { settings });
                }
            }
            Msg::Shuffle => cx.emit("rmhtube:queue:shuffle", &Nothing {}),
            Msg::Remove(id) => queue::item_event(cx, "rmhtube:queue:remove", &id),
            Msg::PlayItem(id) => {
                if self.room.as_ref().is_some_and(Room::is_leader) {
                    queue::item_event(cx, "rmhtube:queue:play_item", &id);
                }
            }
            Msg::Vote(id) => queue::item_event(cx, "rmhtube:queue:vote", &id),
            Msg::History => self.history = !self.history,
            Msg::ReAdd(id) => queue::re_add(self, cx, &id),
            Msg::Queue(what) => queue::update(self, app_, cx, what),
            Msg::Chat(what) => chat::update(self, cx, what),
            Msg::Members(what) => members::update(self, cx, what),
            Msg::Settings(what) => panels::update(self, app_, cx, what),
            Msg::TypingGone(user, n) => {
                if self.typing.get(&user) == Some(&n) {
                    self.typing.remove(&user);
                    if let Some(room) = &mut self.room {
                        room.typing_users.retain(|id| *id != user);
                    }
                }
            }
            Msg::NoticeGone(id) => {
                if self.added.as_ref().is_some_and(|a| a.0 == id) {
                    self.added = None;
                }
            }
            Msg::Heat(url) => {
                if url == self.heat_of {
                    let key = crate::engine::party::media_key(&url);
                    let path = ["/api/rmhtube/heat?url=", &super::encode(&key)].concat();
                    cx.get(&path, move |answer| app(Msg::HeatFound(Box::new((url, answer)))));
                }
            }
            Msg::HeatFound(found) => {
                #[derive(Deserialize)]
                struct Heat {
                    buckets: Vec<Bucket>,
                }
                let (url, answer) = *found;
                if url == self.heat_of {
                    self.heat = answer.found::<Heat>().map(|h| h.buckets).unwrap_or_default();
                }
            }
            Msg::Cues(found) => {
                #[derive(Deserialize)]
                struct Cues {
                    cues: Vec<Cue>,
                }
                let (track, answer) = *found;
                if let Some((id, cues)) = &mut self.cues
                    && *id == track
                    && let Some(found) = answer.found::<Cues>()
                {
                    *cues = found.cues;
                }
            }
        }
    }

    fn play_pause(&mut self, app_: &mut Stage, cx: &mut Cx<App>) {
        let Some(room) = &self.room else { return };
        if !room.is_leader() {
            let text = use_t("c-rmhtube").s("only-leader-playback", "Only the leader can control playback");
            app_.toast(cx, "info", text.into());
            return;
        }
        let playing = room.video_state.playing;
        let now = self.server_now(cx.clock);
        // Re-anchored at the projected position, so the button answers the press.
        let state = VideoState {
            current_time: extrapolate(&room.video_state, now),
            playing: !playing,
            updated_at: now,
            rev: room.video_state.rev + 1.0,
            ..room.video_state.clone()
        };
        self.set_video_state(state, cx.clock);
        cx.emit(if playing { tick_c2s::PAUSE } else { tick_c2s::PLAY }, &Nothing {});
        self.tick(app_, cx, true);
    }

    fn control(&mut self, app_: &mut Stage, cx: &mut Cx<App>) {
        let Some(room) = &self.room else { return };
        if room.is_host() {
            members::target(cx, "rmhtube:room:set_leader", &room.my_user_id);
            return;
        }
        cx.emit("rmhtube:room:request_control", &Nothing {});
        let text = use_t("c-rmhtube").s("control-requested", "Asked the host and leader for control");
        app_.toast(cx, "info", text.into());
    }

    fn open(&mut self, panel: Panel) {
        self.sheet = Some(match panel {
            Panel::Shortcuts => Sheet::Shortcuts,
            Panel::BanList => Sheet::BanList,
            Panel::Invite => Sheet::Invite { expiry: "24h".into(), uses: 0, copied: false },
            Panel::Settings => Sheet::Settings(Box::new(RoomForm::of(self.room.as_ref()))),
            Panel::Report => Sheet::Report {
                kind: "tube-room",
                id: self.code.clone(),
                reason: String::new(),
                details: String::new(),
                sending: false,
            },
        });
    }

    fn field(&mut self, app_: &mut Stage, cx: &mut Cx<App>, field: Field, value: String) {
        match field {
            Field::Chat | Field::GifQuery | Field::EmojiQuery => chat::field(self, cx, field, value),
            Field::AddUrl | Field::AddTitle | Field::AddStart | Field::SaveName | Field::PlaylistName => {
                queue::field(self, field, value);
            }
            Field::Label | Field::Lang => queue::field(self, field, value),
            Field::BanReason => {
                if let Some(Sheet::Ban { reason, .. }) = &mut self.sheet {
                    *reason = value;
                }
            }
            Field::ReportDetails => {
                if let Some(Sheet::Report { details, .. }) = &mut self.sheet {
                    *details = value.chars().take(panels::REPORT_DETAILS_MAX).collect();
                }
            }
            Field::Reactions | Field::Password | Field::MaxMembers => panels::field(self, app_, field, value),
        }
    }

    /// Escape closes what is open; the other keys are the room's shortcuts, which the page's side hands over.
    pub fn key(&self, key: &Key) -> Option<Msg> {
        // While `:names:` are offered the composer hands its keys here.
        if self.chat.suggesting() {
            return match key.key.as_str() {
                "ArrowDown" => Some(Msg::Chat(chat::Act::Move(1))),
                "ArrowUp" => Some(Msg::Chat(chat::Act::Move(-1))),
                "Enter" | "Tab" => Some(Msg::Chat(chat::Act::Take)),
                "Escape" => Some(Msg::Chat(chat::Act::Dismiss)),
                _ => None,
            };
        }
        if key.key == "Escape" {
            return Some(if self.sheet.is_some() { Msg::Close } else { Msg::Port("escape".into()) });
        }
        // `SHORTCUTS`: by the place on the keyboard, and the help by its `?`.
        let shortcut = match key.code.as_str() {
            "Slash" => key.key == "?",
            "Space" | "ArrowLeft" | "ArrowRight" | "ArrowUp" | "ArrowDown" => true,
            "KeyM" | "KeyF" | "KeyT" | "KeyC" | "KeyN" | "KeyP" => true,
            _ => false,
        };
        shortcut.then(|| Msg::Port(["shortcut|", &key.code].concat()))
    }

    /// A press or an answer of the watch-party games.
    pub fn games(&mut self, app_: &mut Stage, msg: super::party::Msg, cx: &mut Cx<App>) {
        let now = self.server_now(cx.clock);
        let Some(room) = &self.room else { return };
        if let Some((kind, text)) = self.party.update(msg, cx, room, now) {
            app_.toast(cx, kind, text);
        }
    }

    pub fn view(&self, app_: &Stage) -> kit::Html {
        view::view(self, app_)
    }
}

/// `activeCueAt`.
fn cue_at(cues: &[Cue], ms: f64) -> Option<String> {
    let found = cues.partition_point(|c| c.start <= ms);
    cues[..found].iter().rev().take(8).find(|c| ms < c.end).map(|c| c.text.clone())
}
