//! Playtest (`playtest.ts`): the play crate's judge on the working chart. There is no store to borrow here: the session
//! has its own settings (the player's, with no modifiers) and run state, so nothing of the player's is touched. What it
//! asks of the page comes back as the engine's effects, for `cx.tape`, `cx.play` and `cx.vibrate`.
//!
//! A playtest can reach no leaderboard: its map's id is `editor:`, the engine and its figures are private, and the
//! effects that report a score are never given out.

use std::collections::BTreeMap;

use kit::tape::{Command, Music};

use super::store::{EditorSong, EditorState, Loop};
use super::types::{EditorNote, to_slices};
use crate::engine::game::{Effect, Env, Feedback, GameEngine};
use crate::engine::modifiers::DEFAULT_MODIFIERS;
use crate::engine::settings::{GameStatus, RunState, Settings};
use crate::engine::types::{BeatMap, Slices};

pub const EDITOR_MAP_PREFIX: &str = "editor:";

pub fn editor_map_id(song_id: &str) -> String {
    [EDITOR_MAP_PREFIX, song_id].concat()
}

pub fn is_editor_map_id(id: &str) -> bool {
    id.starts_with(EDITOR_MAP_PREFIX)
}

#[derive(Debug, PartialEq, Eq)]
pub struct PlaytestForbidden;

/// An editor's map is never scored.
pub fn assert_submittable(map_id: &str) -> Result<(), PlaytestForbidden> {
    if is_editor_map_id(map_id) { Err(PlaytestForbidden) } else { Ok(()) }
}

/// The map the engine plays.
pub fn build_playtest_map(song: &EditorSong, notes: &[EditorNote]) -> BeatMap {
    BeatMap {
        id: editor_map_id(&song.id),
        name: song.title.clone(),
        artist: song.artist.clone(),
        audio_url: song.audio_url.clone(),
        bpm: if song.bpm > 0.0 { song.bpm } else { 120.0 },
        slices: Slices::Flat(to_slices(notes)),
        ..BeatMap::default()
    }
}

/// A resolved note, for the timeline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HitMark {
    pub hit: bool,
    /// `performance.now()` when it was resolved.
    pub at: f64,
}

pub struct PlaytestSession {
    engine: GameEngine,
    settings: Settings,
    run: RunState,
    map: BeatMap,
    hits: BTreeMap<String, HitMark>,
    loop_range: Option<Loop>,
    from: f64,
    last_time: f64,
    scan_cursor: usize,
    /// The track is there and was started.
    begun: bool,
    stopped: bool,
}

impl PlaytestSession {
    /// Loads the chart. With `preloaded` false the track is asked for, and [`Self::loaded`] starts it once
    /// `cx.music.track` is ready or has failed; with true it starts now.
    #[allow(clippy::too_many_arguments)]
    pub fn start(
        song: &EditorSong,
        notes: &[EditorNote],
        from: f64,
        loop_range: Option<Loop>,
        player: &Settings,
        music: &Music,
        now: f64,
        preloaded: bool,
        assets: &kit::asset::Assets,
    ) -> (Self, Vec<Effect>) {
        let mut settings = player.clone();
        settings.modifiers = DEFAULT_MODIFIERS;
        let mut session = Self {
            engine: {
                let mut engine = GameEngine::new();
                engine.assets = assets.clone();
                engine
            },
            settings,
            run: RunState::default(),
            map: build_playtest_map(song, notes),
            hits: BTreeMap::new(),
            loop_range,
            from,
            last_time: from,
            scan_cursor: 0,
            begun: false,
            stopped: false,
        };
        let map = session.map.clone();
        let mut fx = session.call(music, now, |engine, env| engine.load_map(map, env, preloaded));
        if preloaded {
            fx.extend(session.play(from, music, now));
        }
        (session, fx)
    }

    fn call(&mut self, music: &Music, now: f64, what: impl FnOnce(&mut GameEngine, &mut Env)) -> Vec<Effect> {
        let mut fx = Vec::new();
        self.run.status = GameStatus::Playing;
        let mut env = Env { settings: &self.settings, run: &mut self.run, music, now, fx: &mut fx };
        what(&mut self.engine, &mut env);
        fx.retain(|effect| !matches!(effect, Effect::Score(_) | Effect::Finish(_) | Effect::Status(_)));
        fx
    }

    fn play(&mut self, from: f64, music: &Music, now: f64) -> Vec<Effect> {
        self.from = from;
        self.last_time = from;
        self.begun = true;
        let mut fx = vec![Effect::Tape(Command::Stop), Effect::Tape(Command::Seek(from.max(0.0)))];
        fx.extend(self.call(music, now, |engine, env| engine.start(env)));
        fx
    }

    /// The track asked for has come, or has not.
    pub fn loaded(&mut self, music: &Music, now: f64) -> Vec<Effect> {
        if self.stopped || self.begun {
            return Vec::new();
        }
        self.play(self.from, music, now)
    }

    /// Once a frame: where the editor scrolls to, and what to carry out.
    pub fn tick(&mut self, music: &Music, now: f64) -> (f64, Vec<Effect>) {
        if self.stopped || !self.begun {
            return (self.last_time, Vec::new());
        }
        let mut fx = self.call(music, now, |engine, env| engine.update(env));
        let time = music.at;
        self.last_time = time;
        self.collect_hits();
        if let Some(range) = self.loop_range.filter(|r| time >= r.end) {
            // Loaded again: the engine's cursor and judgements only move forward.
            let map = self.map.clone();
            fx.extend(self.call(music, now, |engine, env| engine.load_map(map, env, true)));
            self.hits.clear();
            self.scan_cursor = 0;
            fx.extend(self.play(range.start, music, now));
        }
        (time, fx)
    }

    /// A key pressed; `at` is `cx.pressed`.
    pub fn press(&mut self, lane: i32, at: Option<f64>, music: &Music, now: f64) -> Vec<Effect> {
        if self.stopped || !self.begun {
            return Vec::new();
        }
        self.call(music, now, |engine, env| engine.submit_input(env, lane, at))
    }

    pub fn release(&mut self, lane: i32, music: &Music, now: f64) -> Vec<Effect> {
        if self.stopped || !self.begun {
            return Vec::new();
        }
        self.call(music, now, |engine, env| engine.submit_release(env, lane))
    }

    /// The judgements to show, each once.
    pub fn drain_feedback(&mut self) -> Vec<Feedback> {
        std::mem::take(&mut self.engine.feedback)
    }

    fn collect_hits(&mut self) {
        let slices = self.engine.slices();
        for (i, slice) in slices.iter().enumerate().skip(self.scan_cursor) {
            let Some(at) = slice.hit_time else {
                // Notes resolve in time order: the next scan starts here.
                self.scan_cursor = i;
                return;
            };
            self.hits.insert(slice.id.clone(), HitMark { hit: slice.hit == Some(true), at });
        }
        self.scan_cursor = slices.len();
    }

    pub fn hit_of(&self, note_id: &str) -> Option<HitMark> {
        self.hits.get(note_id).copied()
    }

    pub fn time(&self) -> f64 {
        self.last_time
    }

    pub fn from(&self) -> f64 {
        self.from
    }

    pub fn looping(&self) -> bool {
        self.loop_range.is_some()
    }

    pub fn map_id(&self) -> &str {
        &self.map.id
    }

    pub fn running(&self) -> bool {
        !self.stopped
    }

    /// Stops, and says where the audio stopped.
    pub fn stop(&mut self, music: &Music) -> (f64, Vec<Effect>) {
        if self.stopped {
            return (self.last_time, Vec::new());
        }
        self.stopped = true;
        if self.begun && music.at != 0.0 && !music.at.is_nan() {
            self.last_time = music.at;
        }
        (self.last_time, vec![Effect::Tape(Command::Stop)])
    }

    /// There is no summary of a playtest run to submit.
    pub fn run_summary(&self) -> Result<std::convert::Infallible, PlaytestForbidden> {
        Err(PlaytestForbidden)
    }
}

/// What a looped playtest loops: two or more selected notes with a beat after them, else the A/B markers.
pub fn selection_range(state: &EditorState) -> Option<Loop> {
    let selected = state.selected_notes();
    if let [first, .., last] = selected.as_slice() {
        let bpm = state.song.as_ref().map_or(0.0, |s| s.bpm);
        let tail = 60.0 / if bpm == 0.0 || bpm.is_nan() { 120.0 } else { bpm };
        if last.time > first.time {
            return Some(Loop { start: (first.time - 0.1).max(0.0), end: last.time + tail });
        }
    }
    state.loop_range
}

/// From the playhead, or the loop. None when no song is open or one is running.
pub fn start_editor_playtest(
    state: &mut EditorState,
    looped: bool,
    player: &Settings,
    music: &Music,
    now: f64,
    preloaded: bool,
    assets: &kit::asset::Assets,
) -> Option<(PlaytestSession, Vec<Effect>)> {
    if state.playtesting {
        return None;
    }
    let song = state.song.as_ref()?;
    let range = if looped { selection_range(state) } else { None };
    let from = range.map_or(state.playhead, |r| r.start);
    let notes = &state.charts[state.active].notes;
    let started = PlaytestSession::start(song, notes, from, range, player, music, now, preloaded, assets);
    state.set_playtesting(true);
    Some(started)
}

/// Stops, and leaves the playhead where the audio stopped.
pub fn stop_editor_playtest(
    state: &mut EditorState,
    session: Option<PlaytestSession>,
    music: &Music,
) -> (f64, Vec<Effect>) {
    let (at, fx) = match session {
        Some(mut session) => session.stop(music),
        None => (state.playhead, Vec::new()),
    };
    state.set_playtesting(false);
    state.set_playhead(at);
    (at, fx)
}
