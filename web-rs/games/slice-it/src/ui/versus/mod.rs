//! Multiplayer: the hub's client (`engine/net/client.ts`), the lobby (`MultiplayerLobby.tsx`), watching
//! (`SpectatorView.tsx`), the live board (`MultiplayerSidebar.tsx`), the results (`MatchResults.tsx`) and the hold
//! for a dropped player (`PauseOverlay` of `GameCanvas.tsx`).
//!
//! `menu` draws [`view`] while [`on`], [`picker`] around the library while [`picking`], and beside a match
//! [`sidebar`], [`pause_overlay`] and [`results`]. With `play` it speaks in the `Match…` intents.

mod board;
mod lobby;
mod parts;
mod watch;

use std::borrow::Cow;

use kit::{Cx, Live, Start, json};
use serde::{Deserialize, Serialize};

use super::{Intent, Msg as Root, Shared};
use crate::engine::constants::{Difficulty, LOBBY_CODE_LENGTH};
use crate::engine::modifiers::for_multiplayer;
use crate::engine::net::events::{self as ev, TeamId, c2s, s2c};
use crate::engine::types::Modifiers;

pub use board::{pause_overlay, results, sidebar};
pub use lobby::{picker, view};

const CHAT_KEEP: usize = 50;
const OUTBOX_LIMIT: usize = 32;
const BROWSE_MS: f64 = 8000.0;

#[derive(Serialize, Deserialize)]
pub enum Msg {
    #[serde(skip)]
    Heard(Live),
    #[serde(skip)]
    Tick(u32),
    #[serde(skip)]
    Browse(u32),
    #[serde(skip)]
    Unsay(u32),
    #[serde(skip)]
    Uncopy(u32),
    #[serde(skip)]
    Settle(u32),
    /// Out of multiplayer, back to the menu.
    Back,
    OpenSettings,
    /// The invite link; `true` for the one that watches.
    Copy(bool),
    TogglePublic,
    ToggleTeams,
    ToggleVoting,
    Team(TeamId),
    Balance,
    Kick(String),
    /// Open the song list, and close it again.
    PickSong,
    ClosePicker,
    Vote(String),
    ToggleMods,
    Level(Difficulty),
    Speed(String),
    Flag(String),
    ChatDraft(String),
    SendChat,
    Ready(bool),
    Start,
    QuickPlay,
    CodeInput(String),
    /// Enter in the code's field, which says when the code is not one.
    EnterCode,
    Join(String),
    Create,
    Watch(String),
    StopWatching,
    Rematch,
    /// Out of the lobby from the match's results.
    LeaveMatch,
}

/// A command to the hub, kept as what it is so that one said while the connection is gone can be said after.
enum Out {
    Create,
    Join(String),
    Quickplay,
    Browse,
    Spectate(String),
    Leave,
    Ready(bool),
    Song(String),
    Settings(ev::Settings),
    Team(TeamId),
    Balance,
    Nominate(String),
    Vote(String),
    Mods(Modifiers),
    Start,
    Loaded,
    Score(ev::ScoreReport),
    Finish(ev::ScoreReport),
    Rematch,
    Chat(String),
    Kick(String),
}

impl Out {
    /// Whether it still means something some seconds later. A score does not.
    fn queued(&self) -> bool {
        !matches!(self, Self::Browse | Self::Leave | Self::Start | Self::Score(_) | Self::Kick(_))
    }

    fn send(&self, cx: &mut Cx<Root>) {
        let none = ev::Empty {};
        match self {
            Self::Create => cx.emit(c2s::CREATE, &ev::Create { is_public: false, code: None }),
            Self::Join(code) => cx.emit(c2s::JOIN, &ev::Code { code }),
            Self::Quickplay => cx.emit(c2s::QUICKPLAY, &none),
            Self::Browse => cx.emit(c2s::BROWSE, &none),
            Self::Spectate(code) => cx.emit(c2s::SPECTATE, &ev::Code { code }),
            Self::Leave => cx.emit(c2s::LEAVE, &none),
            Self::Ready(ready) => cx.emit(c2s::READY, &ev::Ready { ready: *ready }),
            Self::Song(song_id) => cx.emit(c2s::SONG, &ev::SongId { song_id }),
            Self::Settings(settings) => cx.emit(c2s::SETTINGS, settings),
            Self::Team(team) => cx.emit(c2s::TEAM, &ev::Team { team: Some(*team) }),
            Self::Balance => cx.emit(c2s::BALANCE, &none),
            Self::Nominate(song_id) => cx.emit(c2s::NOMINATE, &ev::SongId { song_id }),
            Self::Vote(song_id) => cx.emit(c2s::VOTE, &ev::SongId { song_id }),
            Self::Mods(modifiers) => cx.emit(c2s::MODS, &ev::Mods { modifiers: *modifiers }),
            Self::Start => cx.emit(c2s::START, &none),
            Self::Loaded => cx.emit(c2s::LOADED, &none),
            Self::Score(report) => cx.emit(c2s::SCORE, report),
            Self::Finish(report) => cx.emit(c2s::FINISH, report),
            Self::Rematch => cx.emit(c2s::REMATCH, &none),
            Self::Chat(text) => cx.emit(c2s::CHAT, &ev::Chat { text }),
            Self::Kick(socket_id) => cx.emit(c2s::KICK, &ev::Kick { socket_id }),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Connection {
    #[default]
    Idle,
    Connecting,
    Connected,
    Reconnecting,
}

/// What a match is for this page: a run of its own, from its load until the room is back in the lobby.
#[derive(Default)]
struct Run {
    /// The chart is loaded and `slice:loaded` has gone.
    loaded: bool,
    finished: bool,
    /// This player's own score, which the hub's echo lags behind.
    mine: Option<ev::ScoreReport>,
}

pub struct State {
    /// The multiplayer screen is wanted.
    open: bool,
    /// The hub was asked for.
    joined: bool,
    connection: Connection,
    outbox: Vec<Out>,
    /// The room to join again after a drop.
    pending: Option<String>,
    /// The room being watched, which is rejoined as a watcher and never seated.
    spectating: Option<String>,
    /// An invite that waits for the connection: its code, and whether it is to watch.
    invite: Option<(String, bool)>,
    /// `?watch=` of the address, and the address without the invite.
    watch_link: bool,
    address: Option<String>,
    self_id: String,
    lobby: Option<ev::LobbySnapshot>,
    public: Vec<ev::PublicLobbyInfo>,
    live: Vec<ev::LiveScore>,
    standings: Option<ev::MatchResults>,
    chat: Vec<ev::ChatMessage>,
    pause: Option<ev::PausePayload>,
    run: Option<Run>,
    /// One load for each match: `loading` is said again as each seat reports in.
    started: bool,
    /// Every seat seen, by the socket it held: a dropped player's is blanked while their score still stands.
    seats: Vec<(String, ev::LobbyPlayer)>,
    order: Vec<String>,
    /// Who went up (true) or down, until it settles.
    moves: Vec<(String, bool)>,
    move_turn: u32,
    picking: bool,
    show_mods: bool,
    code_input: String,
    draft: String,
    sent_mods: Option<Modifiers>,
    notice: Option<Cow<'static, str>>,
    notice_turn: u32,
    copied: bool,
    copy_turn: u32,
    ticking: bool,
    tick_turn: u32,
    browse_turn: u32,
    /// `Date.now()` of the last message.
    now: f64,
}

impl State {
    pub fn new(shared: &mut Shared, start: &Start, cx: &mut Cx<Root>) -> Self {
        let invite = start.query("lobby");
        let watch_link = start.query("watch").is_some_and(|watch| !watch.is_empty());
        if let Some(code) = invite {
            shared.ask(Intent::Versus(Some(code.to_owned())));
        }
        Self {
            open: false,
            joined: false,
            connection: Connection::Idle,
            outbox: Vec::new(),
            pending: None,
            spectating: None,
            invite: None,
            watch_link,
            // What else the address said is the library's, which writes it again itself.
            address: invite.map(|_| String::new()),
            self_id: String::new(),
            lobby: None,
            public: Vec::new(),
            live: Vec::new(),
            standings: None,
            chat: Vec::new(),
            pause: None,
            run: None,
            started: false,
            seats: Vec::new(),
            order: Vec::new(),
            moves: Vec::new(),
            move_turn: 0,
            picking: false,
            show_mods: false,
            code_input: String::new(),
            draft: String::new(),
            sent_mods: None,
            notice: None,
            notice_turn: 0,
            copied: false,
            copy_turn: 0,
            ticking: false,
            tick_turn: 0,
            browse_turn: 0,
            now: cx.clock,
        }
    }

    fn say(&mut self, cx: &mut Cx<Root>, text: impl Into<Cow<'static, str>>) {
        self.notice = Some(text.into());
        self.notice_turn += 1;
        cx.later(4000.0, Root::Versus(Msg::Unsay(self.notice_turn)));
    }

    fn emit(&mut self, cx: &mut Cx<Root>, out: Out) {
        if !self.joined {
            return;
        }
        if self.connection == Connection::Connected {
            out.send(cx);
        } else if out.queued() {
            if self.outbox.len() >= OUTBOX_LIMIT {
                self.outbox.remove(0);
            }
            self.outbox.push(out);
        }
    }

    fn me(&self) -> Option<&ev::LobbyPlayer> {
        self.lobby.as_ref()?.players.iter().find(|p| p.socket_id == self.self_id)
    }

    fn is_host(&self) -> bool {
        self.me().is_some_and(|me| me.is_host)
    }

    /// Asks for the public rooms, and again every eight seconds while there is no room to be in.
    fn browse(&mut self, cx: &mut Cx<Root>) {
        if !self.open || self.connection != Connection::Connected || self.lobby.is_some() || self.spectating.is_some() {
            return;
        }
        self.browse_turn += 1;
        self.emit(cx, Out::Browse);
        cx.later(BROWSE_MS, Root::Versus(Msg::Browse(self.browse_turn)));
    }

    /// The wait that counts the vote and the hold down, and notices a change of modifiers made elsewhere.
    fn tick(&mut self, cx: &mut Cx<Root>) {
        if !self.ticking && (self.lobby.is_some() || self.pause.is_some()) {
            self.ticking = true;
            self.tick_turn += 1;
            cx.later(250.0, Root::Versus(Msg::Tick(self.tick_turn)));
        }
    }

    /// The server clamps what it is sent and echoes it, so the roster shows what will be used. Sent when it changes,
    /// never because a snapshot came: that would answer itself for ever.
    fn mind_mods(&mut self, shared: &Shared, cx: &mut Cx<Root>) {
        if self.lobby.is_none() || self.spectating.is_some() {
            self.sent_mods = None;
        } else if self.sent_mods != Some(shared.settings.modifiers) {
            self.sent_mods = Some(shared.settings.modifiers);
            self.emit(cx, Out::Mods(shared.settings.modifiers));
        }
    }

    /// Forgets the room and the match (`resetMultiplayer`).
    fn reset(&mut self) {
        self.pending = None;
        self.spectating = None;
        self.lobby = None;
        self.live.clear();
        self.standings = None;
        self.chat.clear();
        self.pause = None;
        self.run = None;
        self.started = false;
        self.seats.clear();
        self.order.clear();
        self.moves.clear();
        self.picking = false;
        self.sent_mods = None;
    }

    fn drop_invite(&mut self, cx: &mut Cx<Root>) {
        self.invite = None;
        if let Some(query) = self.address.take() {
            cx.address(&["?", &query].concat());
        }
    }

    /// Leaves the room and the hub, and the screen with them.
    fn close(&mut self, cx: &mut Cx<Root>) {
        self.emit(cx, Out::Leave);
        if self.joined {
            cx.leave();
        }
        self.reset();
        self.drop_invite(cx);
        self.open = false;
        self.joined = false;
        self.connection = Connection::Idle;
        self.outbox.clear();
        self.public.clear();
    }

    fn open(&mut self, shared: &Shared, code: Option<&str>, cx: &mut Cx<Root>) {
        self.open = true;
        if let Some(code) = code {
            match ev::normalize_lobby_code(code) {
                // A code that is not one is never sent: it would be said again at every reconnection.
                None => {
                    let said =
                        kit::use_t("r-slice-it").s("mp-invite-invalid", "That invite link is not a valid lobby code.");
                    self.say(cx, said);
                    self.drop_invite(cx);
                }
                Some(code) => self.invite = Some((code, self.watch_link)),
            }
        }
        if shared.user.is_none() || !shared.has_hub {
            return;
        }
        if !self.joined {
            self.joined = true;
            self.connection = Connection::Connecting;
            cx.join(ev::SOCKET_PATH, |live| Root::Versus(Msg::Heard(live)));
        } else {
            self.follow_invite(cx);
            self.browse(cx);
        }
    }

    fn follow_invite(&mut self, cx: &mut Cx<Root>) {
        if self.connection != Connection::Connected || self.lobby.is_some() {
            return;
        }
        match self.invite.take() {
            Some((code, true)) => self.spectate(code, cx),
            Some((code, false)) => drop(self.enter(code, cx)),
            None => {}
        }
    }

    /// `joinLobby`: false when it is not a code at all.
    fn enter(&mut self, code: String, cx: &mut Cx<Root>) -> bool {
        let Some(code) = ev::normalize_lobby_code(&code) else { return false };
        self.pending = Some(code.clone());
        self.spectating = None;
        self.emit(cx, Out::Join(code));
        true
    }

    /// Watching takes no seat, so it is not what a reconnection claims one for.
    fn spectate(&mut self, code: String, cx: &mut Cx<Root>) {
        let Some(code) = ev::normalize_lobby_code(&code) else { return };
        self.pending = None;
        self.spectating = Some(code.clone());
        self.emit(cx, Out::Spectate(code));
    }

    /// The host pressed Start (or the hub sends a returning socket straight to the match): ask for the chart, once.
    fn begin(&mut self, shared: &mut Shared, song_id: String) {
        if self.spectating.is_some() || self.started || song_id.is_empty() {
            return;
        }
        self.started = true;
        self.stop_picking(shared);
        self.run = Some(Run::default());
        shared.ask(Intent::StartRun { song_id, chart_id: None, multiplayer: true });
    }

    /// The library goes back to opening songs.
    fn stop_picking(&mut self, shared: &mut Shared) {
        if std::mem::take(&mut self.picking) {
            shared.ask(Intent::ChooseSong(false));
        }
    }

    /// The run is over for this page, however it ended.
    fn end_run(&mut self, shared: &mut Shared) {
        if self.run.take().is_some() {
            shared.ask(Intent::MatchOver);
        }
        self.standings = None;
        self.pause = None;
        self.started = false;
    }

    fn heard(&mut self, shared: &mut Shared, live: Live, cx: &mut Cx<Root>) {
        match live {
            Live::Connected { again } => {
                self.connection = Connection::Connected;
                if again {
                    // A new seat may be given its modifiers again.
                    self.sent_mods = None;
                    // A new socket: the room has forgotten this one. A watcher goes back to watching.
                    if let Some(code) = self.spectating.clone() {
                        Out::Spectate(code).send(cx);
                    } else if let Some(code) =
                        self.lobby.as_ref().map(|lobby| lobby.code.clone()).or_else(|| self.pending.clone())
                    {
                        Out::Join(code).send(cx);
                    }
                }
                // After the rejoin, so what waited lands in a room that has this seat again.
                for out in std::mem::take(&mut self.outbox) {
                    out.send(cx);
                }
                self.follow_invite(cx);
                self.browse(cx);
            }
            Live::Lost => self.connection = Connection::Reconnecting,
            Live::Event(name, data) => self.event(shared, &name, &data, cx),
        }
    }

    fn event(&mut self, shared: &mut Shared, name: &str, data: &str, cx: &mut Cx<Root>) {
        match name {
            s2c::LOBBY => {
                let Some(lobby) = json::read::<ev::LobbySnapshot>(data) else { return };
                if self.spectating.is_none() {
                    self.pending = Some(lobby.code.clone());
                }
                for player in lobby.players.iter().filter(|p| !p.socket_id.is_empty()) {
                    match self.seats.iter_mut().find(|(id, _)| *id == player.socket_id) {
                        Some((_, seat)) => *seat = player.clone(),
                        None => self.seats.push((player.socket_id.clone(), player.clone())),
                    }
                }
                let before = self.lobby.as_ref().map(|had| had.state);
                let waiting = lobby.state == ev::LobbyState::Waiting;
                self.lobby = Some(lobby);
                // The ballot shut, or the choosing went to someone else.
                if !self.is_host() && self.lobby.as_ref().is_some_and(|lobby| lobby.vote.is_none()) {
                    self.stop_picking(shared);
                }
                if waiting {
                    self.started = false;
                    if before.is_some_and(|before| before != ev::LobbyState::Waiting) {
                        self.end_run(shared);
                    }
                }
                self.ranked(cx);
            }
            s2c::JOINED => {
                let Some(joined) = json::read::<ev::Joined>(data) else { return };
                self.pending = Some(joined.code);
                self.self_id = joined.socket_id;
            }
            s2c::ERROR => {
                let code = json::read::<ev::LobbyError>(data).map(|error| error.code).unwrap_or_default();
                // A room that is not there is not asked for again.
                if self.lobby.is_none() && matches!(code.as_str(), "not_found" | "full" | "") {
                    self.pending = None;
                }
                self.say(cx, parts::error_message(if code.is_empty() { "not_found" } else { &code }));
            }
            s2c::BROWSE_RESULT => self.public = json::read(data).unwrap_or_default(),
            s2c::LOADING => {
                let Some(status) = json::read::<ev::LoadingStatus>(data) else { return };
                // The song has been in the snapshot since the host picked it.
                let song = self.lobby.as_ref().and_then(|lobby| Some(lobby.song.as_ref()?.id.clone()));
                if let Some(song) = song {
                    self.begin(shared, song);
                }
                if self.run.is_some() {
                    shared.ask(Intent::MatchLoading(status.players));
                }
            }
            s2c::COUNTDOWN => {
                let Some(countdown) = json::read::<ev::CountdownPayload>(data) else { return };
                if self.run.is_some() {
                    shared.ask(Intent::MatchCountdown { starts_at: countdown.starts_at });
                }
            }
            s2c::START => {
                self.standings = None;
                self.live.clear();
                if let Some(start) = json::read::<ev::MatchStartPayload>(data) {
                    self.begin(shared, start.song.id);
                }
            }
            s2c::SCORES => {
                self.live = json::read(data).unwrap_or_default();
                self.ranked(cx);
            }
            s2c::RESULTS => self.standings = json::read(data),
            s2c::CHAT => {
                if let Some(message) = json::read(data) {
                    self.chat.push(message);
                    let over = self.chat.len().saturating_sub(CHAT_KEEP);
                    self.chat.drain(..over);
                }
            }
            s2c::KICKED => {
                let reason = json::read::<ev::Kicked>(data).map(|kicked| kicked.reason).unwrap_or_default();
                // The lobby screen stays, with the reason on it.
                self.end_run(shared);
                self.reset();
                let t = kit::use_t("c-game");
                let said = if reason == "removed_by_host" {
                    t.s("kicked-by-host", "The host removed you from the lobby.")
                } else {
                    t.s("kicked-generic", "You left the lobby.")
                };
                self.say(cx, said);
                self.browse(cx);
            }
            s2c::PAUSE => {
                self.pause = json::read(data);
                if self.run.is_some() {
                    shared.ask(Intent::MatchPause);
                }
            }
            s2c::RESUME => {
                self.pause = None;
                let Some(resume) = json::read::<ev::ResumePayload>(data) else { return };
                if self.run.is_some() {
                    shared.ask(Intent::MatchResume { resume_at: resume.resume_at });
                }
            }
            _ => {}
        }
    }

    /// Marks who moved when the order of the board changes.
    fn ranked(&mut self, cx: &mut Cx<Root>) {
        if self.run.is_none() {
            self.order.clear();
            return;
        }
        let order: Vec<String> = board::rows(self).into_iter().map(|row| row.socket_id).collect();
        if order == self.order {
            return;
        }
        let mut moved = false;
        for (at, id) in order.iter().enumerate() {
            let Some(was) = self.order.iter().position(|had| had == id).filter(|was| *was != at) else { continue };
            self.moves.retain(|(had, _)| had != id);
            self.moves.push((id.clone(), at < was));
            moved = true;
        }
        self.order = order;
        if moved {
            self.move_turn += 1;
            cx.later(1600.0, Root::Versus(Msg::Settle(self.move_turn)));
        }
    }
}

/// Whether the multiplayer screen is the stage: not while a match is being played.
pub fn on(state: &State) -> bool {
    state.open && state.run.is_none()
}

/// Whether the lobby is choosing a song from the library.
pub fn picking(state: &State) -> bool {
    on(state) && state.picking
}

pub fn update(state: &mut State, shared: &mut Shared, msg: Msg, cx: &mut Cx<Root>) {
    state.now = cx.clock;
    match msg {
        Msg::Heard(live) => {
            // Said by a connection that has been left since.
            if state.joined {
                state.heard(shared, live, cx);
            }
        }
        Msg::Tick(turn) => {
            if turn == state.tick_turn {
                state.ticking = false;
            }
        }
        Msg::Browse(turn) => {
            if turn == state.browse_turn {
                state.browse(cx);
            }
        }
        Msg::Unsay(turn) => {
            if turn == state.notice_turn {
                state.notice = None;
            }
        }
        Msg::Uncopy(turn) => {
            if turn == state.copy_turn {
                state.copied = false;
            }
        }
        Msg::Settle(turn) => {
            if turn == state.move_turn {
                state.moves.clear();
            }
        }
        Msg::Back => {
            state.stop_picking(shared);
            state.close(cx);
            shared.ask(Intent::Menu);
        }
        Msg::OpenSettings => shared.ask(Intent::Settings),
        Msg::Copy(watch) => {
            let Some(lobby) = &state.lobby else { return };
            let to = [shared.path.as_str(), "?lobby=", &lobby.code, if watch { "&watch=1" } else { "" }].concat();
            state.copied = true;
            state.copy_turn += 1;
            // One that did not take it is no longer said to have.
            let turn = state.copy_turn;
            cx.copy(&Start::address_of(&to), move |done| Root::Versus(Msg::Uncopy(if done { 0 } else { turn })));
            cx.later(2000.0, Root::Versus(Msg::Uncopy(state.copy_turn)));
            let said = if watch {
                kit::use_t("r-slice-it").s("mp-watch-link-copied", "Spectator link copied to clipboard!")
            } else {
                kit::use_t("c-game").s("invite-link-copied", "Invite link copied to clipboard!")
            };
            state.say(cx, said);
        }
        Msg::TogglePublic => {
            if let Some(on) = state.lobby.as_ref().map(|lobby| !lobby.is_public) {
                state.emit(cx, Out::Settings(ev::Settings { is_public: Some(on), ..Default::default() }));
            }
        }
        Msg::ToggleTeams => {
            if let Some(on) = state.lobby.as_ref().map(|lobby| !lobby.teams_enabled) {
                state.emit(cx, Out::Settings(ev::Settings { teams: Some(on), ..Default::default() }));
            }
        }
        Msg::ToggleVoting => {
            if let Some(on) = state.lobby.as_ref().map(|lobby| !lobby.voting_enabled) {
                state.emit(cx, Out::Settings(ev::Settings { voting: Some(on), ..Default::default() }));
            }
        }
        Msg::Team(team) => state.emit(cx, Out::Team(team)),
        Msg::Balance => state.emit(cx, Out::Balance),
        Msg::Kick(socket_id) => state.emit(cx, Out::Kick(socket_id)),
        Msg::PickSong => {
            if state.lobby.as_ref().is_some_and(|lobby| lobby.vote.is_some()) || state.is_host() {
                state.picking = true;
                shared.ask(Intent::ChooseSong(true));
            }
        }
        Msg::ClosePicker => state.stop_picking(shared),
        Msg::Vote(song_id) => state.emit(cx, Out::Vote(song_id)),
        Msg::ToggleMods => state.show_mods = !state.show_mods,
        Msg::Level(level) => patch(shared, cx, |m| m.difficulty = level),
        Msg::Speed(value) => {
            if let Some(speed) = json::read::<f64>(&value) {
                patch(shared, cx, |m| m.speed = (speed * 10.0 + 0.5).floor() / 10.0);
            }
        }
        Msg::Flag(key) => patch(shared, cx, |m| {
            let on = !m.flag(&key);
            m.set_flag(&key, on);
        }),
        Msg::ChatDraft(text) => state.draft = text,
        Msg::SendChat => {
            let text = std::mem::take(&mut state.draft).trim().to_owned();
            if !text.is_empty() {
                state.emit(cx, Out::Chat(text));
            }
        }
        Msg::Ready(ready) => state.emit(cx, Out::Ready(ready)),
        Msg::Start => state.emit(cx, Out::Start),
        Msg::QuickPlay => state.emit(cx, Out::Quickplay),
        Msg::CodeInput(text) => {
            state.code_input = text.to_uppercase().chars().take(LOBBY_CODE_LENGTH).collect();
        }
        Msg::EnterCode => {
            if !state.enter(state.code_input.clone(), cx) {
                let said = kit::use_t("r-slice-it").s("mp-code-invalid", "A lobby code is 6 letters and numbers.");
                state.say(cx, said);
            }
        }
        Msg::Join(code) => drop(state.enter(code, cx)),
        Msg::Create => state.emit(cx, Out::Create),
        Msg::Watch(code) => state.spectate(code, cx),
        Msg::StopWatching => {
            state.emit(cx, Out::Leave);
            state.reset();
            state.drop_invite(cx);
            state.browse(cx);
        }
        Msg::Rematch => state.emit(cx, Out::Rematch),
        Msg::LeaveMatch => {
            state.emit(cx, Out::Leave);
            state.end_run(shared);
            state.close(cx);
            shared.ask(Intent::Menu);
        }
    }
    state.mind_mods(shared, cx);
    state.tick(cx);
}

/// A change to the reader's own modifiers, held to what a match allows.
fn patch(shared: &mut Shared, cx: &mut Cx<Root>, change: impl FnOnce(&mut Modifiers)) {
    let mut modifiers = shared.settings.modifiers;
    change(&mut modifiers);
    shared.settings.set_modifiers(for_multiplayer(modifiers));
    shared.settings.save(cx);
}

pub fn intent(state: &mut State, shared: &mut Shared, intent: &Intent, cx: &mut Cx<Root>) {
    state.now = cx.clock;
    match intent {
        Intent::Versus(code) => state.open(shared, code.as_deref(), cx),
        // Quitting a match leaves its room. Outside one the lobby's own buttons leave.
        Intent::Menu => {
            if state.run.is_some() {
                state.run = None;
                state.close(cx);
            }
        }
        Intent::SongChosen(id) => {
            if state.picking {
                // Only the id crosses; the server reads the row, for the lobby or for the ballot.
                let voting = state.lobby.as_ref().is_some_and(|lobby| lobby.vote.is_some());
                state.emit(cx, if voting { Out::Nominate(id.clone()) } else { Out::Song(id.clone()) });
                state.stop_picking(shared);
            }
        }
        Intent::MatchLoaded => {
            if let Some(run) = &mut state.run {
                run.loaded = true;
                state.emit(cx, Out::Loaded);
            }
        }
        Intent::MatchScore { report, finished } => {
            if let Some(run) = &mut state.run {
                run.mine = Some(*report);
                run.finished |= *finished;
                // The end of a run is kept through a drop; a score on the way is worse late than never.
                state.emit(cx, if *finished { Out::Finish(*report) } else { Out::Score(*report) });
                state.ranked(cx);
            }
        }
        // The next `loading` tries again, rather than leaving the room waiting on this seat.
        Intent::RunFailed if state.run.as_ref().is_some_and(|run| !run.loaded) => {
            state.run = None;
            state.started = false;
        }
        _ => {}
    }
    state.tick(cx);
}

#[cfg(test)]
mod tests {
    use super::*;
    use kit::cx::User;
    use kit::diff::check;

    #[test]
    fn a_match_from_invite_to_results_draws_well_formed_screens() {
        let start = Start::with(Some(User { id: "u1".into(), ..User::default() }), &[]);
        let mut cx = Cx::new(0.0, 1_000.0, 1);
        let mut shared = Shared::new(&start, &mut cx);
        shared.has_hub = true;
        let mut state = State::new(&mut shared, &start, &mut cx);
        intent(&mut state, &mut shared, &Intent::Versus(Some("abc123".into())), &mut cx);
        let hear = |state: &mut State, shared: &mut Shared, live: Live| {
            let mut cx = Cx::new(0.0, 1_000.0, 1);
            update(state, shared, Msg::Heard(live), &mut cx);
            for html in [view(state, shared), sidebar(state, shared), results(state, shared), pause_overlay(state)] {
                let html = html.into_string();
                check(&html).unwrap_or_else(|error| panic!("{error}: {html}"));
            }
        };
        hear(&mut state, &mut shared, Live::Connected { again: false });
        let event = |name: &str, data: &str| Live::Event(name.into(), data.into());
        hear(
            &mut state,
            &mut shared,
            event(
                s2c::BROWSE_RESULT,
                r#"[{"code":"ABC123","hostName":"Ada","playerCount":1,"maxPlayers":8,"songTitle":null}]"#,
            ),
        );
        hear(&mut state, &mut shared, event(s2c::JOINED, r#"{"code":"ABC123","socketId":"s1"}"#));
        let lobby = r#"{"code":"ABC123","hostSocketId":"s1","isPublic":false,"state":"waiting","maxPlayers":8,"song":{"id":"x","title":"T","artist":"A","coverUrl":null,"duration":61,"bpm":120},"queue":[],"pickerSeat":0,"mode":"standard","teamsEnabled":true,"votingEnabled":true,"vote":{"closesAt":9000,"nominations":[{"song":{"id":"x","title":"T","artist":"A","coverUrl":null,"duration":61,"bpm":120},"nominatedBy":"Ada","voters":["s1"]}]},"players":[{"socketId":"s1","userId":"u1","name":"Ada","avatarUrl":null,"ready":false,"isHost":true,"disconnected":false,"spectating":false,"team":"a","modifiers":{},"scoreMultiplier":1.2}]}"#;
        hear(&mut state, &mut shared, event(s2c::LOBBY, lobby));
        assert!(state.lobby.is_some() && on(&state));
        state.show_mods = true;
        hear(
            &mut state,
            &mut shared,
            event(s2c::CHAT, r#"{"id":"1","socketId":"s1","name":"Ada","text":"hi","at":1}"#),
        );
        hear(&mut state, &mut shared, event(s2c::LOADING, r#"{"players":[],"deadline":1}"#));
        assert!(!on(&state) && state.run.is_some());
        hear(
            &mut state,
            &mut shared,
            event(
                s2c::SCORES,
                r#"[{"socketId":"s2","score":10,"combo":1,"maxCombo":1,"accuracy":0.5,"health":100,"done":false}]"#,
            ),
        );
        hear(
            &mut state,
            &mut shared,
            event(s2c::PAUSE, r#"{"peers":[{"userId":null,"userName":"Bo"}],"kickAt":5000,"pausesLeft":1}"#),
        );
        assert!(pause_overlay(&state).into_string().contains("Bo"));
        hear(
            &mut state,
            &mut shared,
            event(s2c::RESUME, r#"{"resumeAt":5000,"countdownSeconds":3,"droppedNames":[]}"#),
        );
        let report = ev::ScoreReport { score: 20.0, ..Default::default() };
        intent(&mut state, &mut shared, &Intent::MatchScore { report, finished: true }, &mut cx);
        hear(
            &mut state,
            &mut shared,
            event(
                s2c::RESULTS,
                r#"{"song":null,"standings":[{"socketId":"s1","userId":"u1","name":"Ada","avatarUrl":null,"score":20,"maxCombo":3,"accuracy":0.9,"modifiers":{},"scoreMultiplier":1,"place":1,"finished":true,"team":"a"}],"teams":[{"team":"a","score":20,"accuracy":0.9,"players":1,"place":1}]}"#,
            ),
        );
        assert!(results(&state, &shared).into_string().contains("slice-mr__row"));
        hear(&mut state, &mut shared, event(s2c::LOBBY, &lobby.replace("\"waiting\"", "\"results\"")));
        hear(&mut state, &mut shared, event(s2c::LOBBY, lobby));
        assert!(state.run.is_none() && on(&state));
        state.spectating = Some("ABC123".into());
        hear(&mut state, &mut shared, Live::Lost);
    }
}
