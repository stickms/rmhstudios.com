//! What a minigame's screen is made of (`components/rmhbox/minigames/MinigameRenderer.tsx`).
//!
//! A module under `games/` has a `State` that is a [`Screen`]: it hears the server, changes on its own [`Screen::Msg`]
//! and draws itself. `data-do=(act(Msg::Submit))` sends it that message again.

use kit::json::{self, Raw};
use kit::sound::Sound;
use kit::{Cx, T};
use maud::{Html, html};
use rmhbox_rules::types::LobbyView;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::app::Msg as App;
use crate::games::GameMsg;

/// What a minigame's screen may know of the room.
pub struct Seen<'a> {
    pub me: &'a str,
    pub lobby: &'a LobbyView<Raw>,
    /// Words of `c-rmhbox`.
    pub t: &'a T,
    /// Seconds left and in all, as the header's ring has them. -1 is endless.
    pub timer: Option<(i64, i64)>,
}

impl Seen<'_> {
    pub fn spectator(&self) -> bool {
        self.lobby.my_role == "spectator"
    }
    pub fn host(&self) -> bool {
        self.lobby.host_user_id == self.me
    }
    pub fn name(&self, user_id: &str) -> &str {
        self.lobby.players.iter().find(|p| p.user_id == user_id).map_or("?", |p| &p.user_name)
    }
}

/// The value of `data-do`, `data-input`, `data-down` and the like. `"$value"` in a message is what a field holds.
pub fn act(msg: impl Into<GameMsg>) -> String {
    kit::act(&App::Game(msg.into()))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Input<'a, D> {
    lobby_id: &'a str,
    action: &'a str,
    data: D,
}

/// What a minigame's message does besides changing its screen.
pub struct Out<'a, 'b> {
    pub(crate) cx: &'a mut Cx<App>,
    pub(crate) lobby_id: &'b str,
    /// The footer's score, while the game counts its own (`liveMinigameScore`).
    pub(crate) score: &'a mut Option<f64>,
    /// Master times effects, 0 for silence.
    pub(crate) volume: f64,
}

impl Out<'_, '_> {
    /// `rmhbox:game:input`.
    pub fn input(&mut self, action: &str, data: impl Serialize) {
        let input = Input { lobby_id: self.lobby_id, action, data };
        self.cx.emit(rmhbox_rules::c2s::GAME_INPUT, &input);
    }
    /// Any other event of the hub, `data` a struct with the fields its schema asks for.
    pub fn emit(&mut self, event: &str, data: &impl Serialize) {
        self.cx.emit(event, data);
    }
    pub fn lobby_id(&self) -> &str {
        self.lobby_id
    }
    pub fn later(&mut self, ms: f64, msg: impl Into<GameMsg>) {
        self.cx.later(ms, App::Game(msg.into()));
    }
    /// Milliseconds since 1970.
    pub fn clock(&self) -> f64 {
        self.cx.clock
    }
    pub fn random(&mut self) -> f64 {
        self.cx.random()
    }
    pub fn play(&mut self, sounds: Vec<Sound>) {
        if self.volume > 0.0 {
            self.cx.play(sounds);
        }
    }
    /// `playSound(name)`: one of the recorded effects (`chime`, `click`, `countdownBeep`, `goFanfare`, `scoreDing`,
    /// `buzzer`, `victoryFanfare`, `swoosh`), at the reader's volume.
    pub fn sfx(&mut self, name: &str) {
        if self.volume > 0.0 {
            self.cx.sample(&["/music/rmhbox/sfx/", name, ".mp3"].concat(), self.volume);
        }
    }
    /// How loud a sound of the game's own is to be, 0 to 1.
    pub fn volume(&self) -> f64 {
        self.volume
    }
    pub fn focus(&mut self, selector: &'static str) {
        self.cx.focus(selector);
    }
    pub fn vibrate(&mut self, ms: u32) {
        self.cx.vibrate(ms);
    }
    pub fn score(&mut self, score: Option<f64>) {
        *self.score = score;
    }
    /// What the pointer does on the canvas, for a game with one.
    pub fn hands(&self) -> &kit::Hands {
        &self.cx.hands
    }
}

/// What came from the server for the game being played.
#[derive(Clone, Copy)]
pub enum Heard<'a> {
    /// `rmhbox:game:state_snapshot`: the whole of what this member may see, as JSON.
    Snapshot(&'a str),
    /// `rmhbox:game:action` without a sequence number: the game's own `{ "type": …, … }`, as JSON.
    Action(&'a str),
}

/// The `type` of an action.
pub fn kind(data: &str) -> String {
    #[derive(Deserialize)]
    struct Kind {
        #[serde(rename = "type", default)]
        kind: String,
    }
    json::read::<Kind>(data).map(|k| k.kind).unwrap_or_default()
}

pub trait Screen: Default {
    type Msg: Serialize + DeserializeOwned + Clone + Into<GameMsg> + 'static;
    fn hear(&mut self, heard: Heard, seen: &Seen, out: &mut Out);
    fn update(&mut self, msg: Self::Msg, seen: &Seen, out: &mut Out);
    fn view(&self, seen: &Seen) -> Html;
    /// A past match as `*HistoryDetail.tsx` draws it. `data` is the match's `gameLog` (`actions`, `initialState`,
    /// `finalResults`, `players`); `seen.lobby.players` are the match's players, and `seen.me` is the reader.
    fn history(_data: &Raw, _seen: &Seen) -> Html {
        html! {}
    }
    /// A key pressed outside a field.
    fn key(&self, _key: &kit::Key) -> Option<Self::Msg> {
        None
    }
    /// Whether the pointer is being followed: [`Screen::frame`] then runs before each frame, and after it `draw`.
    fn moving(&self) -> bool {
        false
    }
    fn frame(&mut self, _out: &mut Out) {}
    /// Draws on the view's `canvas data-canvas`.
    #[cfg(target_arch = "wasm32")]
    fn draw(&mut self, _on: &kit::browser::Canvas) {}
}
