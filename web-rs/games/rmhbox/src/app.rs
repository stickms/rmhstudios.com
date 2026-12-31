//! The app around the minigames (`app/routes/rmhbox*`, `components/rmhbox`): one page for all its addresses, so that the
//! hub stays joined while the reader moves between them.

use kit::json;
use kit::{Cx, Html, Key, Live, Start, T, use_t};
use rmhbox_rules::types::{LobbyState, LobbyView, PublicLobby, VoteCandidate};
use rmhbox_rules::{c2s, s2c};
use serde::{Deserialize, Serialize};

use crate::activity::{self, Activity};
use crate::game::{Heard, Out, Seen};
use crate::games::{Active, GameMsg};
use crate::pad::{Pad, PadMsg};
use crate::pages::{PageMsg, Pages};
use crate::presets::{PresetMsg, Presets};
use crate::store::{self, Persisted, Store, UserSettings};
use crate::wire::{self, Val};

/// Where the hub listens.
pub const HUB: &str = "/rmhbox-ws/";

/// The addresses the app answers.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Route {
    #[default]
    Landing,
    Lobby(String),
    Minigames,
    History(String),
    Player(String),
    Controller(String),
    /// The Discord Activity's root, its picker.
    Gateway,
    /// RMH Box inside Discord.
    Activity,
}

impl Route {
    pub fn of(path: &str) -> Self {
        let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
        match parts.as_slice() {
            ["discord"] => Route::Gateway,
            ["discord", "rmhbox"] => Route::Activity,
            ["controller", code] => Route::Controller((*code).to_owned()),
            ["rmhbox", "minigames"] => Route::Minigames,
            ["rmhbox", "minigames", id, "history"] => Route::History((*id).to_owned()),
            ["rmhbox", "players", id] => Route::Player((*id).to_owned()),
            ["rmhbox", code] => Route::Lobby((*code).to_owned()),
            _ => Route::Landing,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Status {
    #[default]
    Connecting,
    Connected,
    Disconnected,
    Error,
}

/// A window over the page. One at a time.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Modal {
    Settings,
    Host,
    Picker,
    /// The game's settings in the lobby: the host changes them, the others read them.
    GameSettings,
    /// A minigame's leaderboard.
    Board(String),
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Game(GameMsg),
    #[serde(skip)]
    Hub(Live),
    #[serde(skip)]
    Discord(kit::discord::Event),
    /// A game picked at the Activity's root.
    Gateway(String),
    /// The vibe the bot launched into this channel, if it did.
    Launched(Option<String>),
    /// A link of the app's own.
    Go(String),
    /// Back or forward.
    #[serde(skip)]
    Went(String),
    Open(Modal),
    Close,
    Theme,
    /// 0 master, 1 effects, 2 music.
    Volume(u8, String),
    Retry,
    Untoast(u32),

    Create,
    JoinInput(String),
    Join,
    JoinCode(String),
    Refresh,
    Browse(u32),
    Quit,

    Leave,
    Ready,
    /// The host's button. It asks twice while somebody is not ready.
    Start,
    ChatInput(String),
    Chat,
    ChatFold,
    Kick(String),
    Transfer(String),
    Promote(String),
    ForceEnd,
    LobbySettings,
    Public,
    MaxPlayers(String),
    MidGame,
    AllowPromotion,
    Pick(String),
    Setting(String, String),
    Toggle(String, bool),
    ResetSettings,
    ConfirmSettings,
    Vote(String),
    Second(u32),
    Skip,
    Pause,
    Join2,
    Spectators,
    Watch(String),
    CopyCode,
    CopyLink,
    /// The clipboard took it (0: it did not).
    Copied(u8),
    Uncopy(u8),
    BackToLobby,

    Page(PageMsg),
    Preset(PresetMsg),
    Pad(PadMsg),
}

#[derive(Default)]
pub struct Vote {
    pub candidates: Vec<VoteCandidate>,
    pub duration: f64,
    pub ends_at: f64,
    pub tallies: std::collections::BTreeMap<String, f64>,
    pub selected: Option<String>,
}

pub struct Toast {
    pub id: u32,
    /// `info`, `success`, `warning` or `error`.
    pub kind: &'static str,
    pub text: String,
}

pub struct App {
    pub t: T,
    pub user: Option<kit::cx::User>,
    pub route: Route,
    pub status: Status,
    /// Whether the hub has been asked for.
    joined: bool,
    pub prefs: UserSettings,
    pub store: Store,
    pub toasts: Vec<Toast>,
    toast_id: u32,
    pub modal: Option<Modal>,

    pub browse: Vec<PublicLobby>,
    browse_round: u32,
    pub join_code: String,
    /// The lobby the reader has left: a snapshot of it that is still on its way is not heeded.
    left: Option<String>,

    pub chat: String,
    pub chat_folded: bool,
    pub lobby_settings_open: bool,
    pub force_primed: bool,
    pub confirm_pick: Option<String>,
    pub spectators_open: bool,
    /// 1 the code was copied, 2 the link.
    pub copied: u8,

    pub vote: Vote,
    second_round: u32,
    pub clock: f64,
    pub instructions: Option<wire::Instructions>,
    pub preload: Vec<wire::Preloading>,
    pub countdown: f64,
    pub results: Option<wire::Results>,
    pub session: Option<wire::Session>,

    pub pages: Pages,
    pub presets: Presets,
    pub pad: Pad,

    pub active: Option<Active>,
    /// Inside Discord.
    pub activity: Option<Activity>,
}

impl App {
    pub fn toast(&mut self, kind: &'static str, text: impl Into<String>, cx: &mut Cx<Msg>) {
        self.toast_id += 1;
        self.toasts.push(Toast { id: self.toast_id, kind, text: text.into() });
        if self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
        cx.later(4000.0, Msg::Untoast(self.toast_id));
    }

    pub fn lobby(&self) -> Option<&LobbyView<kit::json::Raw>> {
        self.store.lobby.as_ref()
    }

    pub fn lobby_id(&self) -> String {
        self.lobby().map(|l| l.lobby_id.clone()).unwrap_or_default()
    }

    pub fn me(&self) -> &str {
        self.lobby().map(|l| l.my_user_id.as_str()).or(self.user.as_ref().map(|u| u.id.as_str())).unwrap_or_default()
    }

    pub fn is_host(&self) -> bool {
        self.lobby().is_some_and(|l| l.host_user_id == l.my_user_id)
    }

    /// What a minigame's screen is given.
    pub fn seen(&self) -> Option<Seen<'_>> {
        let lobby = self.lobby()?;
        let timer = self.store.timer.map(|t| (t.remaining, t.total));
        Some(Seen { me: &lobby.my_user_id, lobby, t: &self.t, timer })
    }

    fn emit(&self, cx: &mut Cx<Msg>, event: &str, data: &impl Serialize) {
        cx.emit(event, data);
    }

    /// Calls the minigame's screen with what it may see and do.
    fn with_game(&mut self, cx: &mut Cx<Msg>, call: impl FnOnce(&mut Active, &Seen, &mut Out)) {
        let Some(mut active) = self.active.take() else { return };
        if let Some(lobby) = &self.store.lobby {
            let timer = self.store.timer.map(|t| (t.remaining, t.total));
            let seen = Seen { me: &lobby.my_user_id, lobby, t: &self.t, timer };
            let volume = self.prefs.master_volume * self.prefs.sfx_volume;
            let mut out = Out { cx, lobby_id: &lobby.lobby_id, score: &mut self.store.score, volume };
            call(&mut active, &seen, &mut out);
        }
        self.active = Some(active);
    }

    /// Makes the minigame's screen when its game is on, and lets go of it when it is over.
    fn sync_game(&mut self, cx: &mut Cx<Msg>) {
        let playing = self.lobby().filter(|l| l.state == LobbyState::Playing);
        let id = playing.and_then(|l| l.current_game.as_ref()).map(|g| g.minigame_id.clone());
        let Some(id) = id.filter(|_| matches!(self.route, Route::Lobby(_) | Route::Landing | Route::Activity)) else {
            if self.lobby().is_none_or(|l| l.state != LobbyState::Playing) {
                self.active = None;
                self.store.score = None;
            }
            return;
        };
        if self.active.as_ref().is_some_and(|a| a.id() == id) {
            return;
        }
        self.active = Active::new(&id);
        if let Some(state) = self.store.game_state.clone() {
            self.with_game(cx, |game, seen, out| game.hear(Heard::Snapshot(&state), seen, out));
        }
        // The stored state is the one the game began with: ask for how it stands now.
        let lobby_id = self.lobby_id();
        self.emit(cx, c2s::GAME_SYNC_REQUEST, &wire::InLobby { lobby_id: &lobby_id });
    }

    /// Joins the hub, for the addresses that have one.
    fn connect(&mut self, cx: &mut Cx<Msg>) {
        if self.joined || self.user.is_none() || !matches!(self.route, Route::Landing | Route::Lobby(_)) {
            return;
        }
        self.joined = true;
        self.status = Status::Connecting;
        cx.join(HUB, Msg::Hub);
    }

    fn enter(&mut self, route: Route, cx: &mut Cx<Msg>) {
        self.route = route;
        (self.modal, self.spectators_open, self.confirm_pick) = (None, false, None);
        self.connect(cx);
        match self.route.clone() {
            Route::Landing => {
                self.pages.panel(cx);
                self.browse(cx);
            }
            Route::Lobby(code) => {
                // Already seated elsewhere or not yet there: the hub answers with what is so.
                if self.status == Status::Connected && self.lobby().is_none_or(|l| l.lobby_id != code) {
                    self.left = None;
                    self.emit(cx, c2s::LOBBY_JOIN, &wire::InLobby { lobby_id: &code });
                }
            }
            route => self.pages.enter(&route, cx),
        }
    }

    pub fn goto(&mut self, path: &str, cx: &mut Cx<Msg>) {
        // Inside Discord the app is one page: its other addresses are not the Activity's.
        if self.activity.is_some() {
            return;
        }
        cx.push(path, "");
        let (path, query) = path.split_once('?').unwrap_or((path, ""));
        self.pages.query = query.to_owned();
        self.enter(Route::of(path), cx);
    }

    /// Asks for the public lobbies now and every ten seconds while the landing page is up.
    fn browse(&mut self, cx: &mut Cx<Msg>) {
        self.browse_round += 1;
        if self.status == Status::Connected {
            self.emit(cx, c2s::LOBBY_BROWSE, &wire::Nothing {});
            self.emit(cx, c2s::LEADERBOARD_FETCH, &wire::Nothing {});
        }
        cx.later(10_000.0, Msg::Browse(self.browse_round));
    }

    fn forget_lobby(&mut self) {
        self.left = self.lobby().map(|l| l.lobby_id.clone());
        self.store.leave();
        self.active = None;
        (self.vote, self.instructions, self.results, self.session) = (Vote::default(), None, None, None);
        self.preload.clear();
        self.chat.clear();
        (self.modal, self.force_primed) = (None, false);
    }

    fn go_home(&mut self, cx: &mut Cx<Msg>) {
        self.forget_lobby();
        if matches!(self.route, Route::Lobby(_)) {
            self.goto("/rmhbox", cx);
        }
    }

    pub fn leave(&mut self, cx: &mut Cx<Msg>) {
        let lobby_id = self.lobby_id();
        if !lobby_id.is_empty() {
            self.emit(cx, c2s::LOBBY_LEAVE, &wire::InLobby { lobby_id: &lobby_id });
        }
        self.go_home(cx);
    }

    fn hub(&mut self, live: Live, cx: &mut Cx<Msg>) {
        match live {
            Live::Connected { again } => {
                self.status = Status::Connected;
                match self.route.clone() {
                    Route::Landing => self.browse(cx),
                    Route::Lobby(code) if !again || self.lobby().is_none() => {
                        self.emit(cx, c2s::LOBBY_JOIN, &wire::InLobby { lobby_id: &code });
                    }
                    Route::Activity => activity::connected(self, cx),
                    _ => {}
                }
                // A ready sent while the line was down was lost.
                if again && self.lobby().is_some_and(|l| l.state == LobbyState::Preloading) {
                    self.ready_to_render(cx);
                }
            }
            Live::Lost => self.status = Status::Disconnected,
            Live::Event(name, data) => self.event(&name, &data, cx),
        }
    }

    fn ready_to_render(&mut self, cx: &mut Cx<Msg>) {
        let lobby_id = self.lobby_id();
        self.emit(cx, c2s::GAME_READY_TO_RENDER, &wire::InLobby { lobby_id: &lobby_id });
    }

    fn state(&self) -> Option<LobbyState> {
        self.lobby().map(|l| l.state)
    }

    /// What follows from the lobby having moved on.
    fn moved_on(&mut self, was: Option<LobbyState>, cx: &mut Cx<Msg>) {
        let now = self.state();
        if was == now {
            return;
        }
        if matches!(now, Some(LobbyState::Playing | LobbyState::Countdown)) {
            self.results = None;
        }
        if now == Some(LobbyState::Preloading) {
            self.ready_to_render(cx);
        }
        if now == Some(LobbyState::Voting) {
            self.second_round += 1;
            cx.later(1000.0, Msg::Second(self.second_round));
        } else if was == Some(LobbyState::Voting) {
            self.vote = Vote::default();
        }
        // A window of the lobby's does not stay over the game.
        if now != Some(LobbyState::Waiting) && matches!(self.modal, Some(Modal::Picker | Modal::GameSettings)) {
            self.modal = None;
        }
    }

    fn event(&mut self, name: &str, data: &str, cx: &mut Cx<Msg>) {
        fn read<T: serde::de::DeserializeOwned + Default>(data: &str) -> T {
            json::read(data).unwrap_or_default()
        }
        let was = self.state();
        match name {
            s2c::LOBBY_CREATED => {
                let made: wire::Created = read(data);
                self.left = None;
                if !made.lobby_id.is_empty() && matches!(self.route, Route::Landing) {
                    self.goto(&format!("/rmhbox/{}", made.lobby_id), cx);
                }
                if !made.lobby_id.is_empty() && self.activity.is_some() {
                    self.emit(cx, c2s::LOBBY_JOIN, &wire::InLobby { lobby_id: &made.lobby_id });
                }
            }
            s2c::LOBBY_STATE_SNAPSHOT => {
                let Some(lobby) = json::read::<LobbyView<kit::json::Raw>>(data) else { return };
                if self.left.as_deref() == Some(lobby.lobby_id.as_str()) {
                    return;
                }
                let code = lobby.lobby_id.clone();
                let had = self.presets_key();
                self.store.sync(lobby);
                if matches!(self.route, Route::Landing) {
                    self.goto(&format!("/rmhbox/{code}"), cx);
                }
                if self.presets_key() != had {
                    self.auto_presets(cx);
                }
            }
            s2c::LOBBY_BROWSE_RESULT => self.browse = read::<wire::Browse>(data).lobbies,
            s2c::LOBBY_KICKED | s2c::LOBBY_DISBANDED => self.go_home(cx),
            s2c::NOT_IN_LOBBY => {
                if self.lobby().is_some() || matches!(self.route, Route::Lobby(_)) {
                    self.go_home(cx);
                }
            }
            s2c::ERROR => {
                let failure: wire::Failure = read(data);
                if failure.code == "LOBBY_NOT_FOUND" {
                    self.go_home(cx);
                }
                if failure.code != "NO_VOICE_CHANNEL" {
                    let text = if failure.message.is_empty() {
                        "An unknown error occurred.".to_owned()
                    } else {
                        failure.message
                    };
                    self.toast("error", text, cx);
                }
            }
            s2c::GAME_ACTION => {
                let action: wire::Action = read(data);
                let picked = self.presets_key();
                // A numbered one changes the lobby; the game hears every one.
                if action.seq.is_none() || self.store.apply(&action) {
                    self.moved_on(was, cx);
                    self.sync_game(cx);
                    self.with_game(cx, |game, seen, out| game.hear(Heard::Action(data), seen, out));
                }
                if self.presets_key() != picked {
                    self.auto_presets(cx);
                }
                return;
            }
            s2c::GAME_STATE_SNAPSHOT => {
                self.store.game_state = Some(data.to_owned());
                if self.active.is_some() {
                    self.with_game(cx, |game, seen, out| game.hear(Heard::Snapshot(data), seen, out));
                } else {
                    self.sync_game(cx);
                }
                return;
            }
            s2c::SPECTATOR_TARGET_STATE => self.store.target = json::read(data),
            s2c::GAME_SETTINGS_OPENED => {
                let opened: wire::SettingsOpened = read(data);
                let had = self.presets_key();
                self.store.settings = Some(store::SettingsState {
                    minigame_id: opened.minigame_id,
                    display_name: opened.display_name,
                    values: opened.current_values,
                    in_lobby: opened.mode != "post-vote",
                });
                if self.presets_key() != had {
                    self.auto_presets(cx);
                }
            }
            s2c::GAME_SETTINGS_UPDATED => {
                if let Some(settings) = &mut self.store.settings {
                    settings.values = read::<wire::SettingsUpdated>(data).current_values;
                }
            }
            s2c::GAME_VOTE_STARTED => {
                let started: wire::VoteStarted = read(data);
                self.vote = Vote {
                    candidates: started.candidates,
                    duration: started.duration_seconds,
                    ends_at: started.ends_at,
                    ..Vote::default()
                };
                self.clock = cx.clock;
            }
            s2c::GAME_VOTE_UPDATE => {
                let update: wire::VoteUpdate = read(data);
                self.vote.tallies = update.tallies;
                self.vote.ends_at = update.ends_at.unwrap_or(self.vote.ends_at);
            }
            s2c::GAME_INSTRUCTIONS => self.instructions = json::read(data),
            s2c::GAME_PRELOAD_START => self.preload.clear(),
            s2c::GAME_PRELOAD_PROGRESS => self.preload = read::<wire::Progress>(data).players,
            s2c::GAME_COUNTDOWN => self.countdown = read::<wire::Countdown>(data).seconds,
            s2c::GAME_ROUND_RESULTS => self.results = json::read(data),
            s2c::GAME_SESSION_RESULTS => self.session = json::read(data),
            s2c::LEADERBOARD_DATA => self.pages.leaderboard_heard(data),
            _ => {}
        }
        self.moved_on(was, cx);
        self.sync_game(cx);
    }

    /// `lobby:minigame` while the host has a form open for it.
    fn presets_key(&self) -> Option<String> {
        let settings = self.store.settings.as_ref()?;
        self.is_host().then(|| format!("{}:{}", self.lobby_id(), settings.minigame_id))
    }

    /// The host's default preset fills the form once when a game is picked.
    fn auto_presets(&mut self, cx: &mut Cx<Msg>) {
        let Some(key) = self.presets_key() else { return };
        let id = self.store.settings.as_ref().map(|s| s.minigame_id.clone()).unwrap_or_default();
        self.presets.auto(&key, &id, cx);
    }

    fn act(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        let lobby_id = self.lobby_id();
        let lobby_id = lobby_id.as_str();
        let in_lobby = wire::InLobby { lobby_id };
        match msg {
            Msg::Game(msg) => self.with_game(cx, |game, seen, out| game.update(msg, seen, out)),
            Msg::Hub(live) => self.hub(live, cx),
            Msg::Discord(event) => activity::heard(self, event, cx),
            Msg::Gateway(game) => activity::pick(self, &game, cx),
            Msg::Launched(slug) => activity::launched(self, slug, cx),
            Msg::Go(path) => self.goto(&path, cx),
            Msg::Went(_) if self.activity.is_some() => {}
            Msg::Went(path) => {
                self.pages.query.clear();
                self.enter(Route::of(&path), cx);
            }
            Msg::Open(modal) => {
                if modal == Modal::Settings {
                    self.presets.load(None, cx);
                }
                if modal == Modal::GameSettings
                    && self.is_host()
                    && let Some(id) = self.store.settings.as_ref().map(|s| s.minigame_id.clone())
                {
                    self.presets.load(Some(id), cx);
                }
                if let Modal::Board(id) = &modal {
                    self.pages.board(id.clone(), false, cx);
                }
                self.modal = Some(modal);
                cx.focus("[role=dialog] button");
            }
            Msg::Close => (self.modal, self.confirm_pick) = (None, None),
            Msg::Theme => {
                self.prefs.theme = if self.prefs.theme == "dark" { "light".into() } else { "dark".into() };
                self.keep_prefs(cx);
            }
            Msg::Volume(which, value) => {
                let Some(value) = value.parse::<f64>().ok().filter(|v| (0.0..=1.0).contains(v)) else { return };
                match which {
                    0 => self.prefs.master_volume = value,
                    1 => self.prefs.sfx_volume = value,
                    _ => self.prefs.music_volume = value,
                }
                self.keep_prefs(cx);
            }
            Msg::Retry if self.activity.is_some() => activity::join(self, cx),
            Msg::Retry => {
                self.joined = false;
                self.connect(cx);
            }
            Msg::Untoast(id) => self.toasts.retain(|t| t.id != id),

            Msg::Create => {
                self.left = None;
                self.emit(cx, c2s::LOBBY_CREATE, &wire::Nothing {});
            }
            Msg::JoinInput(code) => self.join_code = code.to_uppercase().chars().take(6).collect(),
            Msg::Join => {
                let code = self.join_code.trim().to_uppercase();
                if code.chars().count() != 6 {
                    let text = if self.activity.is_some() {
                        self.t.s("room-code-length-error", "Room code must be 6 characters")
                    } else {
                        self.t_r().s("room-code-length", "Room code must be 6 characters")
                    };
                    self.toast("warning", text, cx);
                } else {
                    self.left = None;
                    self.emit(cx, c2s::LOBBY_JOIN, &wire::InLobby { lobby_id: &code });
                }
            }
            Msg::JoinCode(code) => {
                self.left = None;
                self.emit(cx, c2s::LOBBY_JOIN, &wire::InLobby { lobby_id: &code });
                self.join_code = code;
            }
            Msg::Refresh => self.emit(cx, c2s::LOBBY_BROWSE, &wire::Nothing {}),
            Msg::Browse(round) => {
                if round == self.browse_round && self.route == Route::Landing {
                    self.browse(cx);
                }
            }
            Msg::Quit => cx.go("/games"),

            Msg::Leave => self.leave(cx),
            Msg::Ready => self.emit(cx, c2s::LOBBY_TOGGLE_READY, &in_lobby),
            Msg::Start => self.start_game(cx),
            Msg::ChatInput(text) => self.chat = text.chars().take(200).collect(),
            Msg::Chat => {
                let content = self.chat.trim().to_owned();
                if !content.is_empty() {
                    self.emit(cx, c2s::LOBBY_CHAT, &wire::Chat { lobby_id, content: &content });
                    self.chat.clear();
                }
            }
            Msg::ChatFold => self.chat_folded = !self.chat_folded,
            Msg::Kick(user) => {
                self.emit(cx, c2s::LOBBY_KICK, &wire::Target { lobby_id, target_user_id: &user });
                if self.modal == Some(Modal::Host) {
                    let text = self.t.with("kicked-player", "Kicked {{userName}}", &[("userName", &self.name(&user))]);
                    self.toast("warning", text, cx);
                }
            }
            Msg::Transfer(user) => {
                self.emit(cx, c2s::LOBBY_TRANSFER_HOST, &wire::Target { lobby_id, target_user_id: &user });
                if self.modal == Some(Modal::Host) {
                    let text = self.t.with(
                        "transferred-host",
                        "Transferred host to {{userName}}",
                        &[("userName", &self.name(&user))],
                    );
                    self.toast("info", text, cx);
                    self.modal = None;
                }
            }
            Msg::Promote(user) => {
                self.emit(cx, c2s::LOBBY_PROMOTE_SPECTATOR, &wire::Promote { lobby_id, user_id: &user });
                let text = self.t.with(
                    "promoted-to-player",
                    "Promoted {{userName}} to player",
                    &[("userName", &self.name(&user))],
                );
                self.toast("success", text, cx);
            }
            Msg::ForceEnd => {
                self.emit(cx, c2s::GAME_FORCE_END, &in_lobby);
                let text = self.t.s("force-ending-game", "Force-ending game…");
                self.toast("info", text, cx);
                self.modal = None;
            }
            Msg::LobbySettings => self.lobby_settings_open = !self.lobby_settings_open,
            Msg::Public | Msg::MidGame | Msg::AllowPromotion | Msg::MaxPlayers(_) => self.change_lobby(msg, cx),
            Msg::Pick(id) => {
                let players = self.lobby().map_or(0, |l| l.players.len());
                let fits =
                    rmhbox_rules::minigame(&id).is_none_or(|g| (g.min_players..=g.max_players).contains(&players));
                // A game the room is the wrong size for is asked for twice.
                if !fits && self.confirm_pick.as_deref() != Some(id.as_str()) {
                    self.confirm_pick = Some(id);
                    return;
                }
                self.emit(cx, c2s::GAME_PICK, &wire::Game { lobby_id, minigame_id: &id });
                (self.modal, self.confirm_pick, self.force_primed) = (None, None, false);
            }
            Msg::Setting(key, value) => self.change_setting(key, &value, cx),
            Msg::Toggle(key, value) => self.send_setting(key, Val::Bool(value), cx),
            Msg::ResetSettings => self.emit(cx, c2s::GAME_RESET_SETTINGS, &in_lobby),
            Msg::ConfirmSettings => self.emit(cx, c2s::GAME_CONFIRM_SETTINGS, &in_lobby),
            Msg::Vote(id) => {
                self.emit(cx, c2s::GAME_CAST_VOTE, &wire::Game { lobby_id, minigame_id: &id });
                self.vote.selected = Some(id);
            }
            Msg::Second(round) => {
                if round == self.second_round && self.state() == Some(LobbyState::Voting) {
                    self.clock = cx.clock;
                    cx.later(1000.0, Msg::Second(round));
                }
            }
            Msg::Skip => {
                let from_state = match self.state() {
                    Some(LobbyState::Instructions) => "INSTRUCTIONS",
                    Some(LobbyState::RoundResults) => "ROUND_RESULTS",
                    _ => "PLAYING",
                };
                self.emit(cx, c2s::GAME_FORCE_SKIP, &wire::Skip { lobby_id, from_state });
            }
            Msg::Pause => self.emit(cx, c2s::GAME_PAUSE_TIMER, &in_lobby),
            Msg::Join2 => self.emit(cx, c2s::LOBBY_REQUEST_PROMOTION, &in_lobby),
            Msg::Spectators => self.spectators_open = !self.spectators_open,
            Msg::Watch(user) => {
                self.emit(cx, c2s::SPECTATOR_SELECT_PLAYER, &wire::Select { lobby_id, target_player_id: &user });
                self.spectators_open = false;
            }
            Msg::CopyCode | Msg::CopyLink => {
                let link = matches!(msg, Msg::CopyLink);
                let text = if link { format!("https://rmhstudios.com/rmhbox/{lobby_id}") } else { lobby_id.to_owned() };
                let which = if link { 2 } else { 1 };
                cx.copy(&text, move |done| Msg::Copied(if done { which } else { 0 }));
            }
            Msg::Copied(which) => {
                self.copied = which;
                cx.later(2000.0, Msg::Uncopy(which));
            }
            Msg::Uncopy(which) => {
                if self.copied == which {
                    self.copied = 0;
                }
            }
            Msg::BackToLobby => self.leave(cx),

            Msg::Page(msg) => self.pages.update(msg, cx),
            Msg::Preset(msg) => crate::presets::update(self, msg, cx),
            Msg::Pad(msg) => self.pad.update(msg, cx),
        }
    }

    /// The landing and lobby pages' own words (`r-rmhbox`).
    pub fn t_r(&self) -> T {
        use_t("r-rmhbox")
    }

    /// The player pages' words.
    pub fn t_stats(&self) -> T {
        use_t("rmhbox-stats")
    }

    pub fn name(&self, user_id: &str) -> String {
        let lobby = self.lobby();
        let player = lobby.and_then(|l| l.players.iter().find(|p| p.user_id == user_id));
        let spectator = lobby.and_then(|l| l.spectators.iter().find(|p| p.user_id == user_id));
        player.map(|p| p.user_name.clone()).or_else(|| spectator.map(|s| s.user_name.clone())).unwrap_or_default()
    }

    /// Whether everybody but the host is ready, and there is somebody to be.
    pub fn all_ready(&self) -> bool {
        self.lobby().is_some_and(|l| {
            l.players.len() >= 2 && l.players.iter().filter(|p| p.user_id != l.host_user_id).all(|p| p.is_ready)
        })
    }

    fn start_game(&mut self, cx: &mut Cx<Msg>) {
        let Some(game) = self.lobby().and_then(|l| l.selected_game.clone()) else { return };
        if !self.all_ready() && !self.force_primed {
            self.force_primed = true;
            return;
        }
        self.force_primed = false;
        let lobby_id = self.lobby_id();
        if game.minigame_id == "__vote__" {
            self.emit(cx, c2s::GAME_START_VOTE, &wire::InLobby { lobby_id: &lobby_id });
        } else {
            let data = wire::Game { lobby_id: &lobby_id, minigame_id: &game.minigame_id };
            self.emit(cx, c2s::GAME_SELECT, &data);
        }
    }

    fn change_lobby(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        let Some(had) = self.lobby().map(|l| l.settings.clone()) else { return };
        #[derive(Serialize, Default)]
        #[serde(rename_all = "camelCase")]
        struct Patch {
            #[serde(skip_serializing_if = "Option::is_none")]
            is_public: Option<bool>,
            #[serde(skip_serializing_if = "Option::is_none")]
            max_players: Option<u32>,
            #[serde(skip_serializing_if = "Option::is_none")]
            allow_mid_game_join: Option<bool>,
            #[serde(skip_serializing_if = "Option::is_none")]
            allow_spectator_promotion: Option<bool>,
        }
        let mut patch = Patch::default();
        match msg {
            Msg::Public => patch.is_public = Some(!had.is_public),
            Msg::MidGame => patch.allow_mid_game_join = Some(!had.allow_mid_game_join),
            Msg::AllowPromotion => patch.allow_spectator_promotion = Some(!had.allow_spectator_promotion),
            Msg::MaxPlayers(n) => patch.max_players = n.parse().ok().filter(|n| (2..=16).contains(n)),
            _ => return,
        }
        let lobby_id = self.lobby_id();
        self.emit(cx, c2s::LOBBY_UPDATE_SETTINGS, &wire::Settings { lobby_id: &lobby_id, settings: patch });
    }

    /// A value from a field, held to the setting's kind and bounds.
    fn change_setting(&mut self, key: String, value: &str, cx: &mut Cx<Msg>) {
        let Some(settings) = &self.store.settings else { return };
        let def = rmhbox_rules::minigame(&settings.minigame_id).and_then(|g| g.settings.iter().find(|s| s.key == key));
        let Some(def) = def else { return };
        let value = match def.kind {
            "integer" | "float" => {
                let Ok(mut n) = value.trim().parse::<f64>() else { return };
                if !n.is_finite() {
                    return;
                }
                let min = def.min.unwrap_or(f64::MIN);
                if def.kind == "integer"
                    && let (Some(min), Some(step)) = (def.min, def.step)
                    && step > 0.0
                {
                    n = f64::from(kit::js::round((n - min) / step)) * step + min;
                }
                Val::Num(n.clamp(min, def.max.unwrap_or(f64::MAX)))
            }
            "boolean" => Val::Bool(value == "true"),
            "text" => Val::Str(value.to_uppercase().chars().take(def.max_length.unwrap_or(16.0) as usize).collect()),
            _ => Val::Str(value.to_owned()),
        };
        self.send_setting(key, value, cx);
    }

    fn send_setting(&mut self, key: String, value: Val, cx: &mut Cx<Msg>) {
        let lobby_id = self.lobby_id();
        let settings = wire::Values::from([(key, value)]);
        self.emit(cx, c2s::GAME_UPDATE_SETTINGS, &wire::Settings { lobby_id: &lobby_id, settings });
    }

    fn keep_prefs(&self, cx: &mut Cx<Msg>) {
        let kept = Persisted { state: store::PersistedState { settings: self.prefs.clone() }, version: 0 };
        cx.store_json(store::SETTINGS_KEY, &kept);
    }
}

impl kit::Game for App {
    const ID: &'static str = "rmhbox";
    const NAME: &'static str = "RMH Box";
    type Msg = Msg;

    /// The app's ground, which every page of it stands on.
    fn cover() -> Html {
        kit::html! {
            div class="app-theme app-wash rmhbox-theme app-light" data-app-theme="light" data-tier="app" {}
        }
    }

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        let prefs = start.read_json::<Persisted>(store::SETTINGS_KEY).unwrap_or_default().state.settings;
        let mut app = App {
            t: use_t("c-rmhbox"),
            user: start.user.clone(),
            route: Route::Landing,
            status: Status::Connecting,
            joined: false,
            prefs,
            store: Store { last_seq: -1, ..Store::default() },
            toasts: Vec::new(),
            toast_id: 0,
            modal: None,
            browse: Vec::new(),
            browse_round: 0,
            join_code: String::new(),
            left: None,
            chat: String::new(),
            chat_folded: false,
            lobby_settings_open: true,
            force_primed: false,
            confirm_pick: None,
            spectators_open: false,
            copied: 0,
            vote: Vote::default(),
            second_round: 0,
            clock: cx.clock,
            instructions: None,
            preload: Vec::new(),
            countdown: 3.0,
            results: None,
            session: None,
            pages: Pages::default(),
            presets: Presets::default(),
            pad: Pad::default(),
            active: None,
            activity: None,
        };
        for key in ["player", "match"] {
            if let Some(value) = start.query(key) {
                app.pages.query.push_str(&format!("{key}={value}&"));
            }
        }
        match Route::of(start.path()) {
            Route::Controller(code) => {
                app.route = Route::Controller(code.clone());
                app.pad.open(code, cx);
            }
            route @ (Route::Gateway | Route::Activity) => {
                app.route = route;
                app.activity = Some(Activity::new(start.search()));
                kit::discord::connect(cx, Msg::Discord);
            }
            route => app.enter(route, cx),
        }
        app
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        self.clock = cx.clock;
        self.act(msg, cx);
        self.sync_game(cx);
        activity::presence(self, cx);
    }

    fn view(&self) -> Html {
        crate::view::page(self)
    }

    fn key(&self, key: &Key) -> Option<Msg> {
        if key.key == "Escape" {
            if self.modal.is_some() {
                return Some(Msg::Close);
            }
            if self.spectators_open {
                return Some(Msg::Spectators);
            }
        }
        if key.dialog {
            return None;
        }
        self.active.as_ref()?.key(key).map(Msg::Game)
    }

    fn address(&self, path: &str, _query: &str) -> Option<Msg> {
        Some(Msg::Went(path.to_owned()))
    }

    /// A finger on the phone's pad: each holds a button of its own.
    fn touch(&self, touch: &kit::Touch) -> Option<Msg> {
        let button = touch.on.strip_prefix("pad-")?;
        Some(Msg::Pad(PadMsg::Press(button.to_owned(), !touch.up)))
    }

    fn playing(&self) -> bool {
        self.lobby().is_some_and(|l| l.state == LobbyState::Playing) || matches!(self.route, Route::Controller(_))
    }

    const CANVAS: bool = true;

    /// The minigame's screen follows the pointer (Minimalist Masterpiece's line).
    fn moving(&self) -> bool {
        self.active.as_ref().is_some_and(Active::moving)
    }
    fn frame(&mut self, cx: &mut Cx<Msg>) {
        self.with_game(cx, |active, _, out| active.frame(out));
    }

    #[cfg(target_arch = "wasm32")]
    fn draw(&mut self, on: &kit::browser::Canvas) {
        if let Some(active) = &mut self.active {
            active.draw(on);
        }
    }
}
