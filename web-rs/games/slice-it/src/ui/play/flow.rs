//! What happens to a run: the engine's door, the load (`useStartRun.ts`), the countdowns, the controls and the score
//! (`useSubmitScore.ts`).

use kit::tape::{Command, Track};
use kit::{Answer, Cx};
use serde::{Deserialize, Serialize};

use super::{Artefacts, Msg, PAD_LANE, PAD_PAUSE, SKIP_TARGET_LEAD_SEC, SKIPPABLE_LEAD_IN_SEC, State};
use crate::engine::beatmap::{GenerateOptions, GeneratedBeatmap, generate_beatmap};
use crate::engine::constants::COUNTDOWN_SECONDS;
use crate::engine::game::{self, Effect, Env, GameEngine};
use crate::engine::net::events::ScoreReport;
use crate::engine::presentation::decode_peak_envelope;
use crate::engine::replay::Replay;
use crate::engine::run::{ChartAnswer, PickedChart, Submitter, map_for_run, picked_chart, run_summary};
use crate::engine::settings::{GameStatus, NowPlaying, RunState};
use crate::engine::timing_advice::offset_advice;
use crate::engine::types::{BeatMap, Modifiers, SliceSong};
use crate::ui::shared::RunModifiers;
use crate::ui::{Intent, Msg as Root, Shared};

/// The most a track may take to arrive and be decoded. The TypeScript bounds the decode alone, at 20 s.
const TRACK_TIMEOUT_MS: f64 = 90_000.0;

/// A run being loaded.
pub struct Load {
    song_id: String,
    chart_id: Option<String>,
    song: Option<Box<SliceSong>>,
    /// The track was asked for and is waited for.
    track: bool,
}

fn say(state: &mut State, progress: f64, text: &str) {
    state.run.loading_progress = progress;
    text.clone_into(&mut state.run.loading_progress_text);
}

/// The run's modifiers: the reader's, or the daily's or a course's.
pub fn modifiers(state: &State, own: Modifiers) -> Modifiers {
    match state.mods {
        Some(RunModifiers::Exactly(mods)) => mods,
        Some(RunModifiers::Gauge) => Modifiers { health_gauge: true, ..own },
        None => own,
    }
}

/// Calls the engine and does what it asks.
fn drive(state: &mut State, shared: &mut Shared, cx: &mut Cx<Root>, call: impl FnOnce(&mut GameEngine, &mut Env)) {
    let own = shared.settings.modifiers;
    shared.settings.modifiers = modifiers(state, own);
    let mut fx = Vec::new();
    {
        let mut env =
            Env { settings: &shared.settings, run: &mut state.run, music: &state.music, now: cx.now, fx: &mut fx };
        call(&mut state.engine, &mut env);
    }
    let mut ended = false;
    let mut reports = Vec::new();
    for effect in fx {
        match effect {
            Effect::Tape(command) => cx.tape(command),
            Effect::Sound(sound) => cx.play(vec![sound]),
            Effect::Vibrate(ms) => cx.vibrate(ms),
            Effect::Status(status) => ended |= status == GameStatus::Finished,
            Effect::Score(report) => reports.push((report, false)),
            Effect::Finish(report) => reports.push((report, true)),
        }
    }
    if ended {
        finished(state, shared, cx);
    }
    shared.settings.modifiers = own;
    for (report, finished) in reports {
        shared.ask(Intent::MatchScore { report: wire(report), finished });
    }
}

fn wire(report: game::ScoreReport) -> ScoreReport {
    ScoreReport {
        score: report.score,
        combo: f64::from(report.combo),
        max_combo: f64::from(report.max_combo),
        accuracy: report.accuracy,
        health: report.health,
    }
}

/// The run has just ended: called with the run's modifiers in the settings.
fn finished(state: &mut State, shared: &mut Shared, cx: &mut Cx<Root>) {
    state.run.countdown = 0;
    state.run.is_paused = false;
    state.listening = None;
    state.panel = false;
    state.holding = None;
    state.skip = false;
    if !state.multiplayer {
        shared.ask(Intent::RunOver {
            song_id: state.run.song_id.clone(),
            stats: Box::new(state.engine.run_stats()),
            run_token: state.run.run_token.clone(),
        });
    }
    let summary = run_summary(&state.run, &shared.settings, state.multiplayer, Some(&state.engine));
    if let Some(summary) = summary
        && state.submit.consider(&summary)
    {
        let turn = state.turn;
        cx.send("POST", "/api/slice-it/score", Some(&summary), move |answer| Root::Play(Msg::Scored(turn, answer)));
    }
}

#[derive(Serialize)]
struct ReplayBody {
    replay: Replay,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Stored {
    id: Option<String>,
}

pub fn scored(state: &mut State, turn: u32, answer: &Answer, cx: &mut Cx<Root>) {
    if turn != state.turn {
        return;
    }
    if let Some(replay) = state.submit.answered(answer.status, &answer.text) {
        cx.send("POST", "/api/slice-it/replay", Some(&ReplayBody { replay }), move |answer| {
            Root::Play(Msg::Replayed(turn, answer))
        });
    }
}

pub fn replayed(state: &mut State, turn: u32, answer: Answer) {
    if turn == state.turn {
        state.submit.replay_uploaded(answer.found::<Stored>().and_then(|stored| stored.id));
    }
}

/* ── The load ─────────────────────────────────────────────────────────── */

pub fn start(
    state: &mut State,
    shared: &mut Shared,
    song_id: &str,
    chart_id: Option<String>,
    multiplayer: bool,
    cx: &mut Cx<Root>,
) {
    // A second press loads nothing twice.
    if state.load.is_some() {
        return;
    }
    state.turn += 1;
    state.counting += 1;
    state.mods = state.next_mods.take();
    state.multiplayer = multiplayer;
    state.match_at = None;
    state.seats.clear();
    state.listening = None;
    state.panel = false;
    state.holding = None;
    state.skip = false;
    state.skipped = false;
    state.hushed = false;
    state.submit = Submitter::default();
    state.artefacts = Artefacts::default();
    state.run = RunState {
        status: GameStatus::Playing,
        selected_chart_id: chart_id.clone(),
        is_loading_song: true,
        ..RunState::default()
    };
    say(state, 0.0, "FETCHING TRACK\u{2026}");
    state.engine.set_multiplayer(multiplayer);
    cx.tape(Command::Stop);
    cx.tape(Command::Volume(shared.settings.music_gain()));
    let level = modifiers(state, shared.settings.modifiers).difficulty.word();
    let turn = state.turn;
    cx.get(&["/api/slice-it/songs/", song_id, "?difficulty=", level].concat(), move |answer| {
        Root::Play(Msg::Song(turn, answer))
    });
    state.load = Some(Load { song_id: song_id.to_owned(), chart_id, song: None, track: false });
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Extra {
    analysis_data: Option<ExtraMap>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct ExtraMap {
    artefacts: Option<ExtraArtefacts>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct ExtraArtefacts {
    sections: Option<Vec<ExtraSection>>,
    envelope: Option<ExtraEnvelope>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct ExtraSection {
    start: f64,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct ExtraEnvelope {
    data: String,
    rate: f64,
}

fn artefacts(text: &str) -> Artefacts {
    let extra = kit::json::read::<Extra>(text).and_then(|extra| extra.analysis_data).and_then(|map| map.artefacts);
    let extra = extra.unwrap_or_default();
    let envelope = extra.envelope.unwrap_or_default();
    Artefacts {
        sections: extra.sections.unwrap_or_default().iter().map(|section| section.start).collect(),
        envelope: decode_peak_envelope(&envelope.data),
        rate: envelope.rate,
    }
}

/// The run could not begin: back to the menu, and no loading screen that never ends.
fn fail(state: &mut State, shared: &mut Shared, cx: &mut Cx<Root>) {
    let multiplayer = state.multiplayer;
    shared.ask(Intent::RunFailed);
    put_away(state, shared, cx);
    if !multiplayer {
        shared.ask(Intent::Menu);
    }
}

pub fn song(state: &mut State, shared: &mut Shared, turn: u32, answer: Answer, cx: &mut Cx<Root>) {
    if turn != state.turn || state.load.is_none() {
        return;
    }
    let found = artefacts(&answer.text);
    let Some(song) = answer.found::<SliceSong>() else { return fail(state, shared, cx) };
    state.artefacts = found;
    state.run.run_token.clone_from(&song.run_token);
    state.run.now_playing =
        Some(NowPlaying { title: song.title.clone(), artist: song.artist.clone(), cover_url: song.cover_url.clone() });
    // The hub counts a match's plays itself. A play count is not worth a wait.
    if !state.multiplayer {
        cx.tell("POST", &["/api/slice-it/songs/", &song.id, "/play"].concat(), None::<&()>);
    }
    say(state, 45.0, "DECODING AUDIO\u{2026}");
    cx.tape(Command::Load(song.audio_url.clone()));
    cx.later(TRACK_TIMEOUT_MS, Root::Play(Msg::Slow(turn)));
    if let Some(load) = &mut state.load {
        load.track = true;
        load.song = Some(Box::new(song));
    }
}

pub fn slow(state: &mut State, shared: &mut Shared, turn: u32, cx: &mut Cx<Root>) {
    if turn == state.turn && state.load.as_ref().is_some_and(|load| load.track) {
        fail(state, shared, cx);
    }
}

pub fn loaded(state: &mut State, shared: &mut Shared, cx: &mut Cx<Root>) {
    let Some(load) = state.load.as_mut().filter(|load| load.track) else { return };
    match state.music.track {
        Track::Ready => {
            load.track = false;
            match load.chart_id.clone().filter(|id| !id.is_empty() && !state.multiplayer) {
                Some(id) => {
                    let turn = state.turn;
                    cx.get(&["/api/slice-it/charts/", &id].concat(), move |answer| {
                        Root::Play(Msg::Chart(turn, answer))
                    });
                }
                None => ready(state, shared, None, cx),
            }
        }
        Track::Failed => fail(state, shared, cx),
        Track::None | Track::Loading => {}
    }
}

/// The picked chart. One that is gone or hidden falls back to the generated one; no answer stops the run.
pub fn chart(state: &mut State, shared: &mut Shared, turn: u32, answer: Answer, cx: &mut Cx<Root>) {
    if turn != state.turn {
        return;
    }
    let Some(load) = &state.load else { return };
    let gone = answer.status == 404 || answer.status == 403;
    let song_id = load.song_id.clone();
    match answer.found::<ChartAnswer>() {
        Some(chart) => ready(state, shared, picked_chart(chart, &song_id), cx),
        None if gone => ready(state, shared, None, cx),
        None => fail(state, shared, cx),
    }
}

/// The track is decoded and the chart is known: to the engine, or to the analyser first where the song has no current
/// chart.
fn ready(state: &mut State, shared: &mut Shared, picked: Option<PickedChart>, cx: &mut Cx<Root>) {
    let Some(song) = state.load.as_ref().and_then(|load| load.song.as_ref()) else { return fail(state, shared, cx) };
    let map = map_for_run(song, picked.as_ref());
    state.run.playing_chart = picked.as_ref().map(PickedChart::playing);
    match map {
        Some(map) => {
            state.load = None;
            play(state, shared, map, cx);
        }
        None => {
            say(state, 55.0, "ANALYZING SPECTRAL FLUX\u{2026}");
            // The analysis holds the page: the words are painted first.
            cx.later(50.0, Root::Play(Msg::Analyse(state.turn)));
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Backfill<'a> {
    analysis_data: &'a GeneratedBeatmap,
}

/// A song with no chart, or one from the old detector: makes it from the track and posts it back, so that this happens
/// once.
pub fn analyse(state: &mut State, shared: &mut Shared, turn: u32, cx: &mut Cx<Root>) {
    if turn != state.turn {
        return;
    }
    let Some(song) = state.load.take().and_then(|load| load.song) else { return };
    let Some(samples) = cx.samples() else { return fail(state, shared, cx) };
    let options = GenerateOptions {
        id: song.id.clone(),
        name: song.title.clone(),
        artist: song.artist.clone(),
        bpm_hint: (song.bpm > 0.0).then_some(song.bpm),
    };
    let generated = generate_beatmap(&samples.channels, samples.rate, options);
    drop(samples);
    let path = ["/api/slice-it/songs/", &song.id, "/patch-analysis"].concat();
    cx.tell("POST", &path, Some(&Backfill { analysis_data: &generated }));
    state.artefacts = Artefacts {
        sections: generated.artefacts.sections.iter().map(|section| section.start).collect(),
        envelope: decode_peak_envelope(&generated.artefacts.envelope.data),
        rate: generated.artefacts.envelope.rate,
    };
    let map = BeatMap { audio_url: song.audio_url.clone(), ..generated.beat_map() };
    play(state, shared, map, cx);
}

fn play(state: &mut State, shared: &mut Shared, map: BeatMap, cx: &mut Cx<Root>) {
    drive(state, shared, cx, |engine, env| engine.load_map(map, env, true));
    say(state, 100.0, "CALIBRATING GAME ENGINE\u{2026}");
    if state.multiplayer {
        say(state, 100.0, "WAITING FOR PLAYERS\u{2026}");
        shared.ask(Intent::MatchLoaded);
    } else {
        state.run.is_loading_song = false;
        count_down(state, cx);
    }
}

/* ── The countdowns ───────────────────────────────────────────────────── */

fn count_down(state: &mut State, cx: &mut Cx<Root>) {
    state.counting += 1;
    state.run.countdown = COUNTDOWN_SECONDS;
    cx.later(1000.0, Root::Play(Msg::Count(state.counting)));
}

/// A second of the solo 3-2-1, the first run's and the results screen's.
pub fn count(state: &mut State, shared: &mut Shared, turn: u32, cx: &mut Cx<Root>) {
    if turn != state.counting || state.run.status == GameStatus::Menu {
        return;
    }
    // Paused, or looked away from: the number waits.
    if state.run.is_paused {
        cx.later(1000.0, Root::Play(Msg::Count(turn)));
        return;
    }
    state.run.countdown = state.run.countdown.saturating_sub(1);
    if state.run.countdown > 0 {
        cx.later(1000.0, Root::Play(Msg::Count(turn)));
        return;
    }
    state.run.status = GameStatus::Playing;
    drive(state, shared, cx, GameEngine::start);
}

/// The server's clock, so that two machines a second apart start together.
pub fn match_countdown(state: &mut State, shared: &mut Shared, at: f64, resumes: bool, cx: &mut Cx<Root>) {
    if !state.playing() {
        return;
    }
    state.counting += 1;
    state.match_at = Some((at, resumes));
    state.run.is_loading_song = false;
    state.run.countdown = 0;
    match_count(state, shared, state.counting, cx);
}

pub fn match_count(state: &mut State, shared: &mut Shared, turn: u32, cx: &mut Cx<Root>) {
    let Some((at, resumes)) = state.match_at.filter(|_| turn == state.counting && state.playing()) else { return };
    let left = ((at - cx.clock) / 1000.0).ceil().max(0.0) as u32;
    let gain = shared.settings.sfx_gain();
    if left != state.run.countdown {
        state.run.countdown = left;
        if left > 0 {
            cx.play(vec![game::sfx(660.0, 0.12, gain * 0.6)]);
        }
    }
    if cx.clock < at {
        cx.later(100.0, Root::Play(Msg::MatchCount(turn)));
        return;
    }
    state.match_at = None;
    state.run.countdown = 0;
    cx.play(vec![game::sfx(880.0, 0.12, gain * 0.8)]);
    state.run.is_paused = false;
    drive(state, shared, cx, |engine, env| if resumes { engine.resume(env) } else { engine.start(env) });
}

pub fn match_pause(state: &mut State, shared: &mut Shared, cx: &mut Cx<Root>) {
    if !state.playing() {
        return;
    }
    state.counting += 1;
    state.match_at = None;
    state.run.countdown = 0;
    drive(state, shared, cx, GameEngine::pause);
}

/* ── The controls ─────────────────────────────────────────────────────── */

pub fn pause(state: &mut State, shared: &mut Shared, cx: &mut Cx<Root>) {
    if !state.playing() || state.multiplayer {
        return;
    }
    state.holding = None;
    drive(state, shared, cx, GameEngine::pause);
    cx.focus("#si-resume");
}

pub fn resume(state: &mut State, shared: &mut Shared, cx: &mut Cx<Root>) {
    state.listening = None;
    // A run paused in its countdown has no track to go on with: the count goes on.
    if state.run.countdown > 0 || state.run.is_loading_song {
        state.run.is_paused = false;
        return;
    }
    drive(state, shared, cx, GameEngine::resume);
}

pub fn restart(state: &mut State, shared: &mut Shared, cx: &mut Cx<Root>) {
    if !state.playing() || state.run.is_loading_song || state.multiplayer {
        return;
    }
    state.listening = None;
    state.counting += 1;
    state.run.countdown = 0;
    state.run.is_paused = false;
    state.skip = false;
    state.skipped = false;
    drive(state, shared, cx, |engine, env| {
        engine.reset(env, None);
        engine.start(env);
    });
}

/// The results' Retry: a 3-2-1 over the field.
pub fn again(state: &mut State, shared: &mut Shared, cx: &mut Cx<Root>) {
    if state.run.status != GameStatus::Finished || state.run.countdown > 0 || state.multiplayer {
        return;
    }
    state.turn += 1;
    state.submit = Submitter::default();
    state.skip = false;
    state.skipped = false;
    drive(state, shared, cx, |engine, env| engine.reset(env, None));
    count_down(state, cx);
}

/// Ends whatever run there is, and says nothing to the other parts.
pub fn put_away(state: &mut State, shared: &mut Shared, cx: &mut Cx<Root>) {
    if state.run.status == GameStatus::Menu && state.load.is_none() {
        return;
    }
    state.turn += 1;
    state.counting += 1;
    state.load = None;
    state.match_at = None;
    state.listening = None;
    state.panel = false;
    state.holding = None;
    state.multiplayer = false;
    state.engine.set_multiplayer(false);
    drive(state, shared, cx, |engine, env| engine.reset(env, None));
    state.run = RunState::default();
    state.mods = None;
}

/// QUIT, EXIT GAME and the results' Menu. `versus` hears the intent and leaves its room.
pub fn quit(state: &mut State, shared: &mut Shared, cx: &mut Cx<Root>) {
    put_away(state, shared, cx);
    shared.ask(Intent::Menu);
}

pub fn escape(state: &mut State, shared: &mut Shared, cx: &mut Cx<Root>) {
    if !state.playing() {
        return;
    }
    if state.multiplayer {
        state.panel = !state.panel;
        if state.panel {
            cx.focus("#si-panel-close");
        }
    } else if state.run.is_paused {
        resume(state, shared, cx);
    } else {
        pause(state, shared, cx);
    }
}

pub fn skip(state: &mut State, shared: &mut Shared, cx: &mut Cx<Root>) {
    let Some(first) = state.engine.slices().first().map(|slice| slice.time) else { return };
    drive(state, shared, cx, |engine, env| engine.seek(env, (first - SKIP_TARGET_LEAD_SEC).max(0.0)));
    state.skip = false;
    state.skipped = true;
}

pub fn capture(state: &mut State, shared: &mut Shared, code: String, cx: &mut Cx<Root>) {
    let Some(lane) = state.listening.take() else { return };
    if code != "Escape" {
        if lane == 0 {
            shared.settings.keybinds.lane1 = code;
        } else {
            shared.settings.keybinds.lane2 = code;
        }
        shared.settings.save(cx);
    }
}

pub fn apply_offset(state: &mut State, shared: &mut Shared, cx: &mut Cx<Root>) {
    let timing = state.engine.timing_stats();
    let Some(advice) = offset_advice(Some(&timing)).filter(|advice| advice.confident) else { return };
    let ms = shared.settings.audio_offset + advice.suggested_delta_ms;
    shared.settings.set_audio_offset(ms);
    shared.settings.save(cx);
}

pub fn press(state: &mut State, shared: &mut Shared, lane: i32, pressed: Option<f64>, cx: &mut Cx<Root>) {
    if !state.open() {
        return;
    }
    let begin = !state.music.begun;
    drive(state, shared, cx, |engine, env| {
        if begin {
            engine.start(env);
        }
        engine.submit_input(env, lane, pressed);
    });
}

pub fn release(state: &mut State, shared: &mut Shared, lane: i32, cx: &mut Cx<Root>) {
    if !state.playing() || state.run.is_paused {
        return;
    }
    drive(state, shared, cx, |engine, env| engine.submit_release(env, lane));
}

/// The page was hidden. A solo run pauses; a match goes on without this player's sound.
pub fn away(state: &mut State, shared: &mut Shared, cx: &mut Cx<Root>) {
    if !state.playing() || state.run.is_paused {
        return;
    }
    if !state.multiplayer {
        pause(state, shared, cx);
    } else if state.music.playing {
        state.hushed = true;
        cx.tape(Command::Pause);
    }
}

/// What is newly held and newly let go on the controllers.
pub fn pads(state: &mut State, shared: &mut Shared, cx: &mut Cx<Root>) {
    let now = cx.hands.pads.clone();
    state.place.gamepad |= !now.is_empty();
    let before = std::mem::replace(&mut state.pads, now.clone());
    for (pad, held) in now.iter().enumerate() {
        let had = before.get(pad).map_or(&[][..], Vec::as_slice);
        for &button in held.iter().filter(|button| !had.contains(button)) {
            if button == PAD_PAUSE {
                escape(state, shared, cx);
            } else if let Some(lane) = lane_of_button(button)
                && state.open()
            {
                #[cfg(target_arch = "wasm32")]
                if state.engine.haptics.is_some() {
                    super::web::rumble(pad, 8.0, state.engine.haptics.unwrap_or_default());
                }
                #[cfg(not(target_arch = "wasm32"))]
                let _ = pad;
                // A pad is polled: there is no moment of the press to give.
                press(state, shared, lane, None, cx);
            }
        }
        for &button in had.iter().filter(|button| !held.contains(button)) {
            if let Some(lane) = lane_of_button(button) {
                release(state, shared, lane, cx);
            }
        }
    }
}

fn lane_of_button(button: u32) -> Option<i32> {
    (0..2).find(|&lane| PAD_LANE[lane].contains(&button)).map(|lane| lane as i32)
}

/// What the window heard since the last frame: the mouse's lane buttons, and what kind of hands there are.
#[cfg(target_arch = "wasm32")]
pub fn heard(state: &mut State, shared: &mut Shared, cx: &mut Cx<Root>) {
    use super::web::Heard;
    for heard in state.web.take() {
        match heard {
            Heard::Mouse { button, down, at } => {
                let code = ["Mouse", &button.to_string()].concat();
                if state.listening.is_some() {
                    if down {
                        capture(state, shared, code, cx);
                    }
                } else if let Some(lane) = state.lane_of(shared, &code) {
                    if !down {
                        release(state, shared, lane, cx);
                    } else if !(state.multiplayer && state.panel) {
                        press(state, shared, lane, Some(at), cx);
                    }
                }
            }
            Heard::Touch => {
                state.place.touch = true;
                state.place.keyboard = false;
            }
            Heard::Key => state.place.keyboard = true,
        }
    }
}

pub fn frame(state: &mut State, shared: &mut Shared, cx: &mut Cx<Root>) {
    if state.hushed && !state.run.is_paused {
        state.hushed = false;
        cx.tape(Command::Play(0.0));
    }
    if state.run.is_loading_song {
        return;
    }
    let first = state.engine.slices().first().map_or(0.0, |slice| slice.time);
    state.skip = !state.skipped
        && !state.multiplayer
        && !state.run.is_paused
        && state.run.countdown == 0
        && first > SKIPPABLE_LEAD_IN_SEC
        && state.music.at < first - SKIP_TARGET_LEAD_SEC;
    // Nothing makes the window valid again once it has closed.
    if !state.skip && state.music.at >= first - SKIP_TARGET_LEAD_SEC && first > 0.0 {
        state.skipped = true;
    }
    if !state.run.is_paused {
        drive(state, shared, cx, GameEngine::update);
    }
}
