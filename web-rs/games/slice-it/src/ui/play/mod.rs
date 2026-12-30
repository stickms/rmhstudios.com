//! A whole run (`GameCanvas.tsx`, `HUD.tsx`, `MarginHud.tsx`, `VolumeMixer.tsx`, `GameOver.tsx`, `useStartRun.ts`,
//! `useSubmitScore.ts`): the load, the countdown, the pause, the input, the results and the score. The judge is
//! `engine::game`; `view` is what is over the canvas, `render` is the canvas itself.
//!
//! `menu` draws [`view`] (or [`view_with`], in a match) while [`on`].

mod flow;
#[cfg(target_arch = "wasm32")]
mod render;
#[cfg(test)]
mod tests;
mod view;
#[cfg(target_arch = "wasm32")]
mod web;

use kit::tape::Music;
use kit::{Answer, Cx, Key, Start};
use serde::{Deserialize, Serialize};

use super::shared::RunModifiers;
use super::{Intent, Msg as Root, Shared};
use crate::engine::game::GameEngine;
use crate::engine::input::lane_for_key;
use crate::engine::net::events::LoadingSeat;
use crate::engine::run::{SubmitResult, Submitter};
use crate::engine::settings::{GameStatus, RunState, haptics};

pub use view::{view, view_with};

/// How long the restart key is held.
const RESTART_HOLD_MS: f64 = 600.0;
/// A lead-in this short is not worth a skip button.
const SKIPPABLE_LEAD_IN_SEC: f64 = 5.0;
/// A skip lands this far before the first note.
const SKIP_TARGET_LEAD_SEC: f64 = 2.0;
/// The standard mapping's buttons for each lane, and Start.
const PAD_LANE: [[u32; 6]; 2] = [[2, 3, 4, 6, 12, 14], [0, 1, 5, 7, 13, 15]];
const PAD_PAUSE: u32 = 9;

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Pause,
    Resume,
    /// The pause menu's RETRY.
    Restart,
    Quit,
    /// The gear: a pause alone, a panel in a match.
    Gear,
    CloseSettings,
    Skip,
    /// The audio offset, by so many ms.
    Offset(i32),
    LaneCover(String),
    /// Master, music, effects.
    Volume(u8, String),
    /// The bind of this lane waits for a key.
    Listen(u8),
    Again,
    Menu,
    ApplyOffset,
    #[serde(skip)]
    Press(i32),
    #[serde(skip)]
    Release(i32),
    #[serde(skip)]
    Escape,
    #[serde(skip)]
    Captured(String),
    #[serde(skip)]
    Hold,
    #[serde(skip)]
    LetGo,
    #[serde(skip)]
    Held(u32),
    #[serde(skip)]
    Count(u32),
    #[serde(skip)]
    MatchCount(u32),
    #[serde(skip)]
    Song(u32, Answer),
    #[serde(skip)]
    Chart(u32, Answer),
    #[serde(skip)]
    Slow(u32),
    Analyse(u32),
    #[serde(skip)]
    Scored(u32, Answer),
    #[serde(skip)]
    Replayed(u32, Answer),
    #[serde(skip)]
    Away,
    /// A key that is the game's and does nothing: the page is not to have it.
    #[serde(skip)]
    Nothing,
}

/// The stored analysis the engine's chart does not keep: the song's sections and its loudness.
#[derive(Default)]
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
struct Artefacts {
    /// Seconds where each section begins.
    sections: Vec<f64>,
    envelope: Vec<u8>,
    rate: f64,
}

/// What the page around the canvas is like. Measured in the browser; a test has a keyboard and a wide window.
struct Place {
    portrait: bool,
    /// `(top, bottom, field's left, field's width)` around the 16:9 field, px.
    room: Option<(f64, f64, f64, f64)>,
    touch: bool,
    keyboard: bool,
    gamepad: bool,
}

pub struct State {
    engine: GameEngine,
    run: RunState,
    /// `cx.music` as of the last message or frame, for the view and the canvas.
    music: Music,
    /// The run: an answer or a wait of another one is late.
    turn: u32,
    load: Option<flow::Load>,
    multiplayer: bool,
    /// The daily's or a course's modifiers: for the next run, and this one.
    next_mods: Option<RunModifiers>,
    mods: Option<RunModifiers>,
    counting: u32,
    /// The server's moment a match starts or resumes at, and whether it resumes.
    match_at: Option<(f64, bool)>,
    seats: Vec<LoadingSeat>,
    listening: Option<u8>,
    panel: bool,
    holding: Option<u32>,
    holds: u32,
    skip: bool,
    skipped: bool,
    pads: Vec<Vec<u32>>,
    /// The track was stopped because the page was hidden, with the run going on.
    hushed: bool,
    submit: Submitter,
    artefacts: Artefacts,
    place: Place,
    #[cfg(target_arch = "wasm32")]
    web: web::Web,
    #[cfg(target_arch = "wasm32")]
    render: render::Render,
}

impl State {
    pub fn new(shared: &mut Shared, start: &Start, cx: &mut Cx<Root>) -> Self {
        let mut engine = GameEngine::new();
        engine.haptics =
            haptics(start.read("rmh:haptics:enabled").as_deref(), start.read("rmh:haptics:intensity").as_deref());
        engine.asset_base = shared.asset("");
        engine.seed_dice((cx.random() * f64::from(i32::MAX)) as i32);
        Self {
            engine,
            run: RunState::default(),
            music: Music::default(),
            turn: 0,
            load: None,
            multiplayer: false,
            next_mods: None,
            mods: None,
            counting: 0,
            match_at: None,
            seats: Vec::new(),
            listening: None,
            panel: false,
            holding: None,
            holds: 0,
            skip: false,
            skipped: false,
            pads: Vec::new(),
            hushed: false,
            submit: Submitter::default(),
            artefacts: Artefacts::default(),
            place: Place { portrait: false, room: None, touch: false, keyboard: true, gamepad: false },
            #[cfg(target_arch = "wasm32")]
            web: web::Web::new(),
            #[cfg(target_arch = "wasm32")]
            render: render::Render::default(),
        }
    }

    /// What became of this run's score, for a match's results.
    pub fn submit_result(&self) -> &SubmitResult {
        &self.submit.result
    }

    fn playing(&self) -> bool {
        self.run.status == GameStatus::Playing
    }

    /// Whether a press reaches the notes.
    fn open(&self) -> bool {
        self.playing() && !self.run.is_paused && self.run.countdown == 0 && !self.run.is_loading_song
    }

    fn lane_of(&self, shared: &Shared, code: &str) -> Option<i32> {
        let settings = &shared.settings;
        lane_for_key(&settings.keybinds, &settings.extra_binds, code).map(|lane| lane as i32)
    }
}

/// Whether a run is the stage: from the start of its load until its results are left.
pub fn on(state: &State, _shared: &Shared) -> bool {
    state.run.status != GameStatus::Menu
}

pub fn update(state: &mut State, shared: &mut Shared, msg: Msg, cx: &mut Cx<Root>) {
    state.music.clone_from(&cx.music);
    match msg {
        Msg::Pause => flow::pause(state, shared, cx),
        Msg::Resume => flow::resume(state, shared, cx),
        Msg::Restart => flow::restart(state, shared, cx),
        Msg::Quit | Msg::Menu => flow::quit(state, shared, cx),
        Msg::Gear => {
            if state.multiplayer {
                state.panel = !state.panel;
                state.listening = None;
                if state.panel {
                    cx.focus("#si-panel-close");
                }
            } else if state.run.is_paused {
                flow::resume(state, shared, cx);
            } else {
                flow::pause(state, shared, cx);
            }
        }
        Msg::CloseSettings => {
            state.panel = false;
            state.listening = None;
        }
        Msg::Skip => flow::skip(state, shared, cx),
        Msg::Offset(by) => {
            let ms = shared.settings.audio_offset + f64::from(by);
            shared.settings.set_audio_offset(ms);
            shared.settings.save(cx);
        }
        Msg::LaneCover(value) => {
            if let Some(value) = kit::json::read::<f64>(&value) {
                shared.settings.set_lane_cover_height(value);
                shared.settings.save(cx);
            }
        }
        Msg::Volume(which, value) => {
            if let Some(value) = kit::json::read::<f64>(&value) {
                match which {
                    0 => shared.settings.set_volume(value),
                    1 => shared.settings.set_music_volume(value),
                    _ => shared.settings.set_sfx_volume(value),
                }
                shared.settings.save(cx);
                cx.tape(kit::tape::Command::Volume(shared.settings.music_gain()));
            }
        }
        Msg::Listen(lane) => {
            state.listening = if state.listening == Some(lane) { None } else { Some(lane) };
            // The button itself would take the Space bar and Enter as its own.
            if state.listening.is_some() {
                cx.focus("#si-run-capture");
            }
        }
        Msg::Captured(code) => flow::capture(state, shared, code, cx),
        Msg::Again => flow::again(state, shared, cx),
        Msg::ApplyOffset => flow::apply_offset(state, shared, cx),
        Msg::Press(lane) => {
            let pressed = cx.pressed;
            flow::press(state, shared, lane, pressed, cx);
        }
        Msg::Release(lane) => flow::release(state, shared, lane, cx),
        Msg::Escape => flow::escape(state, shared, cx),
        Msg::Hold => {
            if !state.multiplayer && state.playing() && !state.run.is_paused && state.holding.is_none() {
                state.holds += 1;
                state.holding = Some(state.holds);
                cx.later(RESTART_HOLD_MS, Root::Play(Msg::Held(state.holds)));
            }
        }
        Msg::LetGo => state.holding = None,
        Msg::Held(turn) => {
            if state.holding == Some(turn) && state.playing() {
                state.holding = None;
                flow::restart(state, shared, cx);
            }
        }
        Msg::Count(turn) => flow::count(state, shared, turn, cx),
        Msg::MatchCount(turn) => flow::match_count(state, shared, turn, cx),
        Msg::Song(turn, answer) => flow::song(state, shared, turn, answer, cx),
        Msg::Chart(turn, answer) => flow::chart(state, shared, turn, answer, cx),
        Msg::Slow(turn) => flow::slow(state, shared, turn, cx),
        Msg::Analyse(turn) => flow::analyse(state, shared, turn, cx),
        Msg::Scored(turn, answer) => flow::scored(state, turn, &answer, cx),
        Msg::Replayed(turn, answer) => flow::replayed(state, turn, answer),
        Msg::Away => flow::away(state, shared, cx),
        Msg::Nothing => {}
    }
}

pub fn intent(state: &mut State, shared: &mut Shared, intent: &Intent, cx: &mut Cx<Root>) {
    state.music.clone_from(&cx.music);
    match intent {
        Intent::StartRun { song_id, chart_id, multiplayer } => {
            flow::start(state, shared, song_id, chart_id.clone(), *multiplayer, cx);
        }
        Intent::RunModifiers(mods) => state.next_mods = Some(*mods),
        Intent::Menu | Intent::MatchOver => flow::put_away(state, shared, cx),
        Intent::MatchLoading(seats) => state.seats.clone_from(seats),
        Intent::MatchCountdown { starts_at } => flow::match_countdown(state, shared, *starts_at, false, cx),
        Intent::MatchResume { resume_at } => flow::match_countdown(state, shared, *resume_at, true, cx),
        Intent::MatchPause => flow::match_pause(state, shared, cx),
        _ => {}
    }
}

pub fn key(state: &State, shared: &Shared, key: &Key) -> Option<Root> {
    if !on(state, shared) {
        return None;
    }
    let play = |msg| Some(Root::Play(msg));
    if state.listening.is_some() {
        return play(Msg::Captured(key.code.clone()));
    }
    if key.dialog {
        return None;
    }
    if key.code == "Escape" {
        return state.playing().then_some(Root::Play(Msg::Escape));
    }
    if key.code == "Backquote" {
        let msg = if key.repeat { Msg::Nothing } else { Msg::Hold };
        return (state.playing() && !state.multiplayer).then_some(Root::Play(msg));
    }
    if !state.open() {
        return None;
    }
    let lane = state.lane_of(shared, &key.code)?;
    // One press is one note.
    play(if key.repeat { Msg::Nothing } else { Msg::Press(lane) })
}

pub fn key_up(state: &State, shared: &Shared, key: &Key) -> Option<Root> {
    if key.code == "Backquote" {
        return state.holding.map(|_| Root::Play(Msg::LetGo));
    }
    if !state.playing() || state.run.is_paused {
        return None;
    }
    state.lane_of(shared, &key.code).map(|lane| Root::Play(Msg::Release(lane)))
}

/// A finger on one of the two halves of the field (`data-touch`).
pub fn touch(state: &State, _shared: &Shared, touch: &kit::Touch) -> Option<Root> {
    let lane = match touch.on.as_str() {
        "si-lane-0" => 0,
        "si-lane-1" => 1,
        _ => return None,
    };
    if !state.playing() {
        return None;
    }
    Some(Root::Play(if touch.up { Msg::Release(lane) } else { Msg::Press(lane) }))
}

/// Frames are asked for while a run is being played, paused or not: the pads and the mouse are read in them.
pub fn moving(state: &State, _shared: &Shared) -> bool {
    state.playing()
}

pub fn frame(state: &mut State, shared: &mut Shared, cx: &mut Cx<Root>) {
    state.music.clone_from(&cx.music);
    if !state.playing() {
        return;
    }
    #[cfg(target_arch = "wasm32")]
    flow::heard(state, shared, cx);
    flow::pads(state, shared, cx);
    flow::frame(state, shared, cx);
}

pub fn loaded(state: &mut State, shared: &mut Shared, cx: &mut Cx<Root>) {
    state.music.clone_from(&cx.music);
    flow::loaded(state, shared, cx);
}

#[cfg(target_arch = "wasm32")]
pub fn draw(state: &mut State, shared: &Shared, on: &kit::browser::Canvas) {
    render::draw(state, shared, on);
}

pub fn away(state: &State, _shared: &Shared) -> Option<Root> {
    (state.playing() && !state.run.is_paused).then_some(Root::Play(Msg::Away))
}

pub fn playing(state: &State, _shared: &Shared) -> bool {
    state.playing()
}
