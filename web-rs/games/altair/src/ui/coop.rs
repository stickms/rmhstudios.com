//! Online co-op: `/altair/multiplayer` and `/altair/multiplayer/<lobbyId>`.
//!
//! # For the game (`ui/mod.rs`)
//!
//! Co-op is chosen by the address the page was opened on, and lasts for the life of the page.
//!
//! - `Msg` has a variant for it, `Coop(coop::Msg)`, and `impl From<coop::Msg> for Msg`.
//! - `Game::new`: `coop: Coop::open::<Msg>(start, cx)`. `Some` means co-op has the screen: draw none of the solo ones.
//! - The solo menu's MULTIPLAYER is `cx.go(coop::PATH)`; a visitor gets the same question React asks first (the server
//!   sends a visitor who opens the address to sign in).
//! - With `let Some(coop) = &mut self.coop`, pass these on:
//!   `update` (`Msg::Coop`), `view` (inside `div class="altair-theme app-page"`), `key`, `moving`, `frame`, `beat`,
//!   `draw`, `playing`, `away`, `address`.
//! - `const CANVAS: bool = true`.
//! - [`Prefs`] is what co-op needs of the settings and the save; give it as it is now, every time.
//!
//! Words are `c-altair` and `r-altair`, by React's keys.
//!
//! `coop_lobby.rs` has the screens before and after a match, `coop_match.rs` the match itself.

#[path = "coop_match.rs"]
mod game;
#[path = "coop_lobby.rs"]
mod lobby;

use kit::{Cx, Html, Key, Live, Start, T, html, json, use_t};
use serde::{Deserialize, Serialize};

use super::store::{META_KEY, Meta, Obj, SETTINGS_KEY, Settings};
use super::web::META_PATH;
use game::Match;
pub use game::Packed;

/// The lobby list. A lobby is one segment further.
pub const PATH: &str = "/altair/multiplayer";
const HUB: &str = "/socket/";
const BROWSE_EVERY_MS: f64 = 10_000.0;
const REOPEN_SECONDS: u32 = 15;

/// Client to hub (`multiplayer/events.ts`).
mod c2s {
    pub const CREATE: &str = "altair:lobby:create";
    pub const JOIN: &str = "altair:lobby:join";
    pub const LEAVE: &str = "altair:lobby:leave";
    pub const BROWSE: &str = "altair:lobby:browse";
    pub const SETTINGS: &str = "altair:lobby:update_settings";
    pub const KICK: &str = "altair:lobby:kick";
    pub const TRANSFER: &str = "altair:lobby:transfer_host";
    pub const CHAT: &str = "altair:lobby:chat";
    pub const CLASS: &str = "altair:class:select";
    pub const READY: &str = "altair:class:ready";
    pub const START: &str = "altair:game:start";
}

/// Hub to client.
mod s2c {
    pub const CREATED: &str = "altair:lobby:created";
    pub const STATE: &str = "altair:lobby:state_snapshot";
    pub const BROWSE_RESULT: &str = "altair:lobby:browse_result";
    pub const KICKED: &str = "altair:lobby:kicked";
    pub const DISBANDED: &str = "altair:lobby:disbanded";
    pub const COUNTDOWN: &str = "altair:game:countdown";
    pub const STARTED: &str = "altair:game:started";
    pub const RESULTS: &str = "altair:game:results";
    pub const JOINED: &str = "altair:game:player_joined";
    pub const LEFT: &str = "altair:game:player_left";
    pub const ERROR: &str = "altair:error";
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    #[serde(skip)]
    Heard(Live),
    /// The reader went back or forward, to this path.
    #[serde(skip)]
    At(String),
    #[serde(skip)]
    MetaLoaded(kit::Answer),
    // ── The lobby list ──
    MaxPlayers(u8),
    Public(bool),
    DoubleTime,
    DropIn,
    Window(u8),
    Create,
    Code(String),
    Join,
    JoinPublic(String),
    Refresh,
    #[serde(skip)]
    Browse(u32),
    #[serde(skip)]
    Refreshed(u32),
    /// Out of co-op, to the solo menu.
    Back,
    // ── The lobby ──
    Leave,
    /// From a screen with no lobby, back to the list.
    ToList,
    Edit,
    SetMax(u8),
    SetPublic(bool),
    ToggleDouble,
    Ready,
    Start,
    Kick(String),
    Transfer(String),
    Picker,
    Class(String),
    Chat(String),
    SendChat,
    Copy,
    #[serde(skip)]
    Copied(bool),
    #[serde(skip)]
    CopyOver(u32),
    Dismiss(u32),
    #[serde(skip)]
    Expire(u32),
    #[serde(skip)]
    Reopen(u32),
    // ── The match ──
    DropInClass(String),
    Pick(usize),
    Focus(usize),
    Menu,
    StickDown,
    StickUp,
    /// Another tab, another app.
    Hidden,
    #[serde(skip)]
    Packed(Packed, Option<String>),
}

impl Msg {
    /// A button or a box of co-op's was pressed: `AltairShell` clicks for those.
    pub fn is_press(&self) -> bool {
        !matches!(
            self,
            Self::Heard(_)
                | Self::At(_)
                | Self::MetaLoaded(_)
                | Self::Code(_)
                | Self::Chat(_)
                | Self::Browse(_)
                | Self::Refreshed(_)
                | Self::Copied(_)
                | Self::CopyOver(_)
                | Self::Expire(_)
                | Self::Reopen(_)
                | Self::Focus(_)
                | Self::StickDown
                | Self::StickUp
                | Self::Hidden
                | Self::Packed(..)
        )
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Status {
    Connecting,
    Connected,
    Failed,
}

// ── What the hub says (`multiplayer/types.ts`) ──

#[derive(Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct LobbySettings {
    max_players: f64,
    visibility: String,
    double_time: bool,
    drop_in_allowed: bool,
    drop_in_window: String,
}

#[derive(Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Player {
    user_id: String,
    user_name: String,
    is_connected: bool,
    is_host: bool,
    slot: f64,
    class_id: Option<String>,
    is_ready: bool,
    color: String,
}

#[derive(Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct ChatMessage {
    id: String,
    user_id: String,
    user_name: String,
    text: String,
    is_system: bool,
}

#[derive(Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Lobby {
    lobby_id: String,
    host_user_id: String,
    state: String,
    settings: LobbySettings,
    players: Vec<Player>,
    chat: Vec<ChatMessage>,
    my_user_id: String,
    run_seed: Option<f64>,
}

impl Lobby {
    fn me(&self) -> Option<&Player> {
        self.players.iter().find(|p| p.user_id == self.my_user_id)
    }
    fn is_host(&self) -> bool {
        self.host_user_id == self.my_user_id
    }
}

#[derive(Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct PublicLobby {
    lobby_id: String,
    host_name: String,
    player_count: f64,
    max_players: f64,
    double_time: bool,
    drop_in_allowed: bool,
    state: String,
}

#[derive(Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct ResultPlayer {
    user_id: String,
    user_name: String,
    class_id: String,
    slot: f64,
    level: f64,
    kills: f64,
    time_survived: f64,
    revives_given: f64,
    revives_received: f64,
    was_alive_at_end: bool,
}

#[derive(Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Results {
    victory: bool,
    shared_kills: f64,
    time_survived: f64,
    bosses_defeated: Vec<String>,
    double_time: bool,
    ended_reason: Option<String>,
    players: Vec<ResultPlayer>,
}

#[derive(Serialize)]
struct Empty {}

/// Every intent that names only the lobby.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct InLobby<'a> {
    lobby_id: &'a str,
}

struct Toast {
    id: u32,
    text: String,
    kind: &'static str,
}

/// What the list's form holds.
struct Form {
    max_players: u8,
    public: bool,
    double_time: bool,
    drop_in: bool,
    window: u8,
    code: String,
}

pub struct Coop {
    status: Status,
    /// The lobby the address names; none on the list.
    at: Option<String>,
    lobby: Option<Lobby>,
    countdown: Option<u32>,
    started: bool,
    results: Option<Results>,
    public: Vec<PublicLobby>,
    refreshing: bool,
    form: Form,
    editing: bool,
    picking: bool,
    chat: String,
    copied: bool,
    reopen_in: u32,
    /// Which wait is still wanted, for each that repeats.
    browse: u32,
    refresh: u32,
    copy: u32,
    reopen: u32,
    toasts: Vec<Toast>,
    toast: u32,
    unlocked: Vec<String>,
    settings: Settings,
    game: Option<Match>,
}

/// A press, as the page carries it.
fn on(msg: Msg) -> String {
    kit::act(&super::Msg::from(msg))
}

fn words() -> (T, T) {
    (use_t("c-altair"), use_t("r-altair"))
}

/// The lobby a path names, if it is one of co-op's.
fn lobby_of(path: &str) -> Option<Option<String>> {
    let rest = path.strip_prefix(PATH)?;
    if rest.is_empty() || rest == "/" {
        return Some(None);
    }
    let one = rest.strip_prefix('/')?.trim_end_matches('/');
    (!one.is_empty() && !one.contains('/')).then(|| Some(one.to_owned()))
}

impl Coop {
    /// Co-op, when the page was opened on one of its paths.
    pub fn open<M: From<Msg> + 'static>(start: &Start, cx: &mut Cx<M>) -> Option<Self> {
        let at = lobby_of(start.path())?;
        // The server sends a visitor to sign in; a page drawn for one all the same goes there.
        if start.user.is_none() {
            cx.go("/login?callbackURL=%2Faltair%2Fmultiplayer");
        }
        let stored = start.read(META_KEY);
        let unlocked = Meta::open(stored.as_deref()).state().strings("unlockedClasses");
        let mut coop = Self {
            status: if start.has_hub() { Status::Connecting } else { Status::Failed },
            at,
            lobby: None,
            countdown: None,
            started: false,
            results: None,
            public: Vec::new(),
            refreshing: false,
            form: Form {
                max_players: 4,
                public: false,
                double_time: false,
                drop_in: true,
                window: 1,
                code: String::new(),
            },
            editing: false,
            picking: false,
            chat: String::new(),
            copied: false,
            reopen_in: 0,
            browse: 0,
            refresh: 0,
            copy: 0,
            reopen: 0,
            toasts: Vec::new(),
            toast: 0,
            unlocked,
            settings: Settings::open(start.read(SETTINGS_KEY).as_deref()),
            game: None,
        };
        if start.user.is_some() {
            cx.get(META_PATH, |answer| M::from(Msg::MetaLoaded(answer)));
            if start.has_hub() {
                cx.join(HUB, |what| M::from(Msg::Heard(what)));
            } else {
                let (_, r) = words();
                coop.toast(r.s("failed-to-connect", "Failed to connect"), "error", cx);
            }
        }
        Some(coop)
    }

    pub fn update<M: From<Msg> + 'static>(&mut self, msg: Msg, cx: &mut Cx<M>) {
        match msg {
            Msg::Heard(what) => self.heard(what, cx),
            Msg::At(path) => {
                if let Some(at) = lobby_of(&path) {
                    match at {
                        Some(id) => self.enter(id, false, cx),
                        // The list sends whoever holds a lobby back to it.
                        None => match self.lobby.as_ref().map(|l| l.lobby_id.clone()) {
                            Some(id) => self.enter(id, true, cx),
                            None => self.list(false, cx),
                        },
                    }
                }
            }
            Msg::MetaLoaded(answer) => {
                #[derive(Deserialize)]
                struct Body {
                    meta: Option<Obj>,
                }
                let data = answer.found::<Body>().and_then(|body| body.meta);
                if let Some(data) = data {
                    let unlocked = data.strings("unlockedClasses");
                    if !unlocked.is_empty() {
                        self.unlocked = unlocked;
                    }
                }
            }
            Msg::Dismiss(id) | Msg::Expire(id) => self.toasts.retain(|toast| toast.id != id),
            Msg::Packed(report, data) => game::packed(report, data, cx),
            msg @ (Msg::DropInClass(_)
            | Msg::Pick(_)
            | Msg::Focus(_)
            | Msg::Menu
            | Msg::StickDown
            | Msg::StickUp
            | Msg::Hidden) => {
                if let Some(game) = &mut self.game {
                    game.update(msg, cx);
                }
            }
            msg => self.lobby_update(msg, cx),
        }
        self.settle(cx);
    }

    fn toast<M: From<Msg> + 'static>(&mut self, text: impl Into<String>, kind: &'static str, cx: &mut Cx<M>) {
        self.toast += 1;
        self.toasts.push(Toast { id: self.toast, text: text.into(), kind });
        cx.later(3_250.0, M::from(Msg::Expire(self.toast)));
    }

    /// The list's page: asked for anew, and again every ten seconds.
    fn browse<M: From<Msg> + 'static>(&mut self, cx: &mut Cx<M>) {
        self.browse += 1;
        cx.emit(c2s::BROWSE, &Empty {});
        cx.later(BROWSE_EVERY_MS, M::from(Msg::Browse(self.browse)));
    }

    /// Goes to the list.
    fn list<M: From<Msg> + 'static>(&mut self, push: bool, cx: &mut Cx<M>) {
        self.at = None;
        if push {
            cx.push(PATH, "Altair Multiplayer | RMH Studios");
        }
        if self.status == Status::Connected {
            self.browse(cx);
        }
    }

    /// Goes to a lobby's page, which asks to join it.
    fn enter<M: From<Msg> + 'static>(&mut self, id: String, push: bool, cx: &mut Cx<M>) {
        if push {
            cx.push(&[PATH, "/", &id].concat(), "Altair Lobby | RMH Studios");
        }
        self.browse += 1;
        cx.emit(c2s::JOIN, &InLobby { lobby_id: &id });
        self.at = Some(id);
    }

    /// `leaveLobby` of the store.
    fn forget(&mut self) {
        self.lobby = None;
        self.countdown = None;
        self.started = false;
        self.results = None;
        self.editing = false;
        self.picking = false;
        self.chat.clear();
    }

    fn heard<M: From<Msg> + 'static>(&mut self, what: Live, cx: &mut Cx<M>) {
        match what {
            Live::Connected { again } => {
                self.status = Status::Connected;
                // Inside the hub's grace this is a no-op; after it, how a guest rejoins the match.
                let held = self.lobby.as_ref().filter(|_| again).map(|l| l.lobby_id.clone());
                match self.at.clone().or(held) {
                    Some(id) => cx.emit(c2s::JOIN, &InLobby { lobby_id: &id }),
                    None => self.browse(cx),
                }
            }
            Live::Lost => self.status = Status::Connecting,
            Live::Event(name, data) => self.event(&name, &data, cx),
        }
    }

    fn event<M: From<Msg> + 'static>(&mut self, name: &str, data: &str, cx: &mut Cx<M>) {
        let (_, r) = words();
        let on_lobby = self.at.is_some();
        match name {
            s2c::STATE => {
                let Some(lobby) = json::read::<Lobby>(data) else { return };
                let id = lobby.lobby_id.clone();
                self.lobby = Some(lobby);
                if !on_lobby {
                    self.enter(id, true, cx);
                }
            }
            s2c::CREATED => {
                #[derive(Deserialize)]
                #[serde(rename_all = "camelCase")]
                struct Made {
                    lobby_id: String,
                }
                if let Some(made) = json::read::<Made>(data).filter(|_| !on_lobby) {
                    self.enter(made.lobby_id, true, cx);
                }
            }
            s2c::BROWSE_RESULT => {
                #[derive(Deserialize)]
                struct Found {
                    #[serde(default)]
                    lobbies: Vec<PublicLobby>,
                }
                if let Some(found) = json::read::<Found>(data) {
                    self.public = found.lobbies;
                    self.refreshing = false;
                }
            }
            s2c::KICKED | s2c::DISBANDED => {
                self.forget();
                if on_lobby {
                    if name == s2c::KICKED {
                        self.toast(r.s("kicked-from-lobby", "You were kicked from the lobby"), "warning", cx);
                    } else {
                        self.toast(r.s("lobby-disbanded", "Lobby was disbanded"), "info", cx);
                    }
                    self.list(true, cx);
                }
            }
            s2c::COUNTDOWN => {
                #[derive(Deserialize)]
                struct Count {
                    seconds: Option<f64>,
                }
                if let Some(count) = json::read::<Count>(data) {
                    self.countdown = count.seconds.map(|s| s as u32);
                }
            }
            s2c::STARTED => {
                self.started = true;
                self.countdown = None;
                self.results = None;
            }
            s2c::RESULTS => {
                let Some(results) = json::read::<Results>(data) else { return };
                self.results = Some(results);
                self.started = false;
                self.reopen += 1;
                self.reopen_in = REOPEN_SECONDS;
                cx.later(1000.0, M::from(Msg::Reopen(self.reopen)));
            }
            s2c::JOINED => {
                #[derive(Deserialize)]
                struct Joined {
                    player: Player,
                }
                let Some(Joined { player }) = json::read::<Joined>(data) else { return };
                if let Some(game) = &mut self.game {
                    game.joined(&player);
                }
                if let Some(lobby) = &mut self.lobby {
                    lobby.players.retain(|p| p.user_id != player.user_id);
                    lobby.players.push(player);
                }
            }
            s2c::LEFT => {
                #[derive(Deserialize)]
                #[serde(rename_all = "camelCase")]
                struct Left {
                    user_id: String,
                }
                let Some(left) = json::read::<Left>(data) else { return };
                if let Some(game) = &mut self.game {
                    game.left(&left.user_id);
                }
                if let Some(lobby) = &mut self.lobby {
                    lobby.players.retain(|p| p.user_id != left.user_id);
                }
            }
            s2c::ERROR if on_lobby => {
                #[derive(Default, Deserialize)]
                #[serde(default)]
                struct Refused {
                    code: String,
                    message: String,
                }
                let Some(refused) = json::read::<Refused>(data) else { return };
                if matches!(refused.code.as_str(), "LOBBY_NOT_FOUND" | "NOT_IN_LOBBY") {
                    self.forget();
                    self.list(true, cx);
                    return;
                }
                let text = match refused.code.as_str() {
                    "NOT_HOST" => r.s("error-not-host", "Only the host can do that.").to_owned(),
                    "NOT_READY" => r
                        .s("error-not-ready", "Everyone needs a class and to be ready before the match can start.")
                        .to_owned(),
                    "NEED_MORE_PLAYERS" => r.s("error-need-more-players", "Co-op needs at least 2 players.").to_owned(),
                    "WRONG_STATE" => {
                        r.s("error-wrong-state", "That is not possible while the match is starting.").to_owned()
                    }
                    _ if refused.message.is_empty() => {
                        r.s("error-generic", "Something went wrong in the lobby.").to_owned()
                    }
                    _ => refused.message,
                };
                self.toast(text, "error", cx);
            }
            _ => {
                if let Some(game) = &mut self.game {
                    game.event(name, data, cx);
                }
            }
        }
    }

    /// Whether the address is a lobby whose match is on.
    fn in_match(&self) -> bool {
        self.at.is_some() && self.lobby.as_ref().is_some_and(|l| l.state == "PLAYING" || self.started)
    }

    /// Makes and ends the match as the lobby says, as the React screen mounts and unmounts.
    fn settle<M: From<Msg> + 'static>(&mut self, cx: &mut Cx<M>) {
        if !self.in_match() {
            if self.game.take().is_some() {
                cx.metronome(None);
            }
            return;
        }
        let Some(lobby) = &self.lobby else { return };
        let game = self.game.get_or_insert_with(|| Match::new(lobby, self.started));
        game.settle(lobby, &self.settings, cx);
    }

    pub fn view(&self) -> Html {
        html! {
            (self.screen())
            @if !self.toasts.is_empty() {
                div class="fixed top-[calc(1rem+var(--safe-top))] left-1/2 -translate-x-1/2 z-9999 flex flex-col gap-2 pointer-events-none"
                    role="status" data-key="coop-toasts" {
                    @for toast in &self.toasts {
                        button type="button" data-key=(toast.id) data-do=(on(Msg::Dismiss(toast.id)))
                            class="pointer-events-auto px-4 py-2.5 rounded-(--altair-radius) text-sm font-medium shadow-(--altair-shadow) cursor-pointer altair-toast-enter"
                            style={ "background-color:var(--altair-toast-bg);color:var(--altair-text);border:1px solid var(--altair-" (toast_color(toast.kind)) ")" } {
                            (toast.text)
                        }
                    }
                }
            }
        }
    }

    pub fn key(&self, key: &Key) -> Option<Msg> {
        self.game.as_ref().and_then(|game| game.key(key, &self.settings))
    }

    pub fn moving(&self) -> bool {
        self.game.is_some()
    }

    pub fn frame<M: From<Msg> + 'static>(&mut self, cx: &mut Cx<M>) {
        let Self { game, lobby, settings, .. } = self;
        if let (Some(game), Some(lobby)) = (game, lobby) {
            game.frame(lobby, settings, cx);
        }
    }

    pub fn beat<M: From<Msg> + 'static>(&mut self, cx: &mut Cx<M>) {
        if let Some(game) = &mut self.game {
            game.beat(cx);
        }
    }

    pub fn playing(&self) -> bool {
        self.game.is_some()
    }

    pub fn away(&self) -> Option<Msg> {
        self.game.as_ref().map(|_| Msg::Hidden)
    }

    pub fn address(&self, path: &str, _query: &str) -> Option<Msg> {
        lobby_of(path).map(|_| Msg::At(path.to_owned()))
    }

    #[cfg(target_arch = "wasm32")]
    pub fn draw(&mut self, on: &kit::browser::Canvas) {
        if let Some(game) = &mut self.game {
            game.draw(on);
        }
    }
}

fn toast_color(kind: &str) -> &str {
    match kind {
        "error" => "danger",
        other => other,
    }
}
