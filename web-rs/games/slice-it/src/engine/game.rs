//! The judge of one run (`engine.ts`). It owns the chart, the clock and every judgement, and knows nothing of a page:
//! what it is told comes in an [`Env`], and what it wants done goes out as [`Effect`]s.

use std::collections::BTreeMap;

use kit::sound::{Sound, To, Wave};
use kit::tape::{Command, Music};
use serde::Serialize;

use super::chart::{prepare_chart, scorable_note_count};
use super::constants::{
    BAD_WINDOW, BOMB_PENALTY, COMBO_BREAK_FULL_INTENSITY, COMBO_BREAK_THRESHOLD, HEALTH_BOMB_DRAIN, HEALTH_MAX,
    HOLD_TICK_MAX_STEP_SEC, HOLD_TICK_POINTS_PER_SECOND, HitResult, INPUT_COOLDOWN_MS, JUDGEMENT_ORDER,
    LEAD_IN_SECONDS, RELEASE_WINDOW_SCALE, SliceType, TICK_FREQ_BEAT, TICK_FREQ_NOTE, TICK_LOOKAHEAD_SEC,
    TICK_VOLUME_SCALE, health_delta, judgement_color,
};
use super::hit_sound_pool::{
    DEFAULT_HIT_SOUND_ID, RANDOM_HIT_SOUND_ID, hit_sound_path, hit_sound_preload_list, hit_sound_sample_ids,
    pick_hit_sound,
};
use super::integrity::{MIN_TIMING_SAMPLES, TimingSummary};
use super::replay::{REPLAY_MAX_INPUTS, Replay, ReplayInput, hit_result_of, judgment_of, replay_mods, replay_seed};
use super::scoring::{accuracy_of, accuracy_weight, calculate_score_multiplier, judge, points_for, timing_scale};
use super::settings::{GameStatus, RunState, Settings};
use super::types::{BeatMap, FailReason, Judgements, RunStats, Slice};

/// The combos that are celebrated.
pub const COMBO_MILESTONES: [u32; 5] = [50, 100, 250, 500, 1000];
pub const OFFSET_RING_SIZE: usize = 64;
/// How often a live score goes to the lobby.
const SCORE_REPORT_INTERVAL_MS: f64 = 200.0;
/// The most dispatch delay the judge gives back, seconds.
const MAX_INPUT_DISPATCH_SEC: f64 = 0.1;

/// Vibration for each judgement, before the strength, ms.
fn haptic_ms(result: HitResult) -> f64 {
    match result {
        HitResult::Marvelous | HitResult::Perfect => 6.0,
        HitResult::Great => 10.0,
        HitResult::Good => 14.0,
        HitResult::Bad => 18.0,
        HitResult::Miss => 28.0,
        HitResult::None => 0.0,
    }
}

/// The hit sound's rate for a note's register.
fn register_pitch(sound: Option<&str>) -> f64 {
    match sound {
        Some("low") => 0.667,
        Some("high") => 1.5,
        _ => 1.0,
    }
}

/// A score as the lobby hears it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScoreReport {
    pub score: f64,
    pub combo: u32,
    pub max_combo: u32,
    pub accuracy: f64,
    pub health: f64,
}

/// What the engine wants done, in order.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    /// For `cx.tape`.
    Tape(Command),
    /// For `cx.play`.
    Sound(Sound),
    /// For `cx.vibrate`.
    Vibrate(u32),
    /// `run.status` has just changed to this.
    Status(GameStatus),
    /// A live score for the lobby (`reportScore`).
    Score(ScoreReport),
    /// The last one of a match, which must arrive (`reportFinish`).
    Finish(ScoreReport),
}

/// What the engine is told at each call.
pub struct Env<'a> {
    pub settings: &'a Settings,
    pub run: &'a mut RunState,
    /// `cx.music`: `at` is what is heard now.
    pub music: &'a Music,
    /// `cx.now`: `performance.now()`.
    pub now: f64,
    pub fx: &'a mut Vec<Effect>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Feedback {
    pub id: u32,
    pub text: &'static str,
    pub lane: i32,
    /// `performance.now()` when it was made.
    pub time: f64,
    pub color: &'static str,
    /// Signed seconds; negative is early.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offset: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct ComboBreak {
    pub at: f64,
    /// 0 to 1: how much was lost.
    pub magnitude: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Milestone {
    pub value: u32,
    pub at: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct PracticeLoop {
    pub start: f64,
    pub end: f64,
}

/// `getState()`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub notes_resolved: u32,
    /// Notes that count toward accuracy: the HUD's denominator.
    pub total_notes: u32,
    pub hit_points: f64,
    pub score: f64,
    pub combo: u32,
    pub max_combo: u32,
    pub accuracy: f64,
    /// The playback rate.
    pub multiplier: f64,
    /// The viewer's clock in a replay, what is heard otherwise.
    pub current_time: f64,
    pub health: f64,
    pub gauge_broken: bool,
    pub failed: bool,
    pub is_full_combo: bool,
    pub is_perfect: bool,
}

/// A value by lane, in the order first set, as a `Map` keeps it.
fn set<T>(map: &mut Vec<(i32, T)>, lane: i32, value: T) {
    match map.iter_mut().find(|(had, _)| *had == lane) {
        Some(entry) => entry.1 = value,
        None => map.push((lane, value)),
    }
}

fn get<T: Copy>(map: &[(i32, T)], lane: i32) -> Option<T> {
    map.iter().find(|(had, _)| *had == lane).map(|(_, value)| *value)
}

pub struct GameEngine {
    /// The vibration's strength, None when off (`settings::haptics`).
    pub haptics: Option<f64>,
    /// What goes before a sample's path: the CDN's origin, or nothing.
    pub asset_base: String,
    /// Popups, newest last, at most twenty. The canvas may take from it.
    pub feedback: Vec<Feedback>,
    /// `Math.random()`'s state, for Shuffle alone.
    dice: i32,
    map: Option<BeatMap>,
    /// The prepared chart, by time.
    slices: Vec<Slice>,
    /// For each note, the first note of the same id: they are resolved as one.
    key: Vec<usize>,
    processed: Vec<bool>,
    /// lane → the held note.
    active_holds: Vec<(i32, usize)>,
    hold_billed_to: Vec<(i32, f64)>,
    hold_credit: f64,
    last_input_time: Vec<(i32, f64)>,
    cursor: usize,
    feedback_id: u32,
    score: f64,
    combo: u32,
    max_combo: u32,
    speed: f64,
    notes_resolved: u32,
    hit_points: f64,
    song_id: String,
    total_notes: u32,
    judgements: Judgements,
    in_multiplayer: bool,
    last_report_at: f64,
    finished: bool,
    health: f64,
    /// Whether nothing ends the run early (a match).
    survive: bool,
    gauge_broken: bool,
    failed: bool,
    fail_reason: Option<FailReason>,
    offset_count: u32,
    offset_mean: f64,
    offset_m2: f64,
    offsets: [f32; OFFSET_RING_SIZE],
    offset_times: [f32; OFFSET_RING_SIZE],
    offset_head: usize,
    combo_break: Option<ComboBreak>,
    last_milestone: u32,
    combo_milestone: Option<Milestone>,
    last_hit_sample: Option<&'static str>,
    recorded: Vec<ReplayInput>,
    replay_truncated: bool,
    replay_input: Option<Vec<ReplayInput>>,
    replay_cursor: usize,
    replay_time: f64,
    unrankable: bool,
    practice_loop: Option<PracticeLoop>,
    autoplay: bool,
    tick_scheduled_to: f64,
    /// Where the track is once this call has stopped or moved it: `(heard, render)`.
    moved: Option<(f64, f64)>,
}

impl Default for GameEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl GameEngine {
    pub fn new() -> Self {
        Self {
            haptics: Some(0.7),
            asset_base: String::new(),
            feedback: Vec::new(),
            dice: 0,
            map: None,
            slices: Vec::new(),
            key: Vec::new(),
            processed: Vec::new(),
            active_holds: Vec::new(),
            hold_billed_to: Vec::new(),
            hold_credit: 0.0,
            last_input_time: Vec::new(),
            cursor: 0,
            feedback_id: 0,
            score: 0.0,
            combo: 0,
            max_combo: 0,
            speed: 1.0,
            notes_resolved: 0,
            hit_points: 0.0,
            song_id: String::new(),
            total_notes: 0,
            judgements: Judgements::default(),
            in_multiplayer: false,
            last_report_at: 0.0,
            finished: false,
            health: HEALTH_MAX,
            survive: false,
            gauge_broken: false,
            failed: false,
            fail_reason: None,
            offset_count: 0,
            offset_mean: 0.0,
            offset_m2: 0.0,
            offsets: [0.0; OFFSET_RING_SIZE],
            offset_times: [0.0; OFFSET_RING_SIZE],
            offset_head: 0,
            combo_break: None,
            last_milestone: 0,
            combo_milestone: None,
            last_hit_sample: None,
            recorded: Vec::new(),
            replay_truncated: false,
            replay_input: None,
            replay_cursor: 0,
            replay_time: 0.0,
            unrankable: false,
            practice_loop: None,
            autoplay: false,
            tick_scheduled_to: 0.0,
            moved: None,
        }
    }

    /// Seeds Shuffle's draws (`cx.random`).
    pub fn seed_dice(&mut self, seed: i32) {
        self.dice = seed;
    }

    /// Enter or leave practice; the run is unrankable while it lasts.
    pub fn set_practice(&mut self, enabled: bool, practice_loop: Option<PracticeLoop>) {
        self.unrankable = enabled || self.autoplay;
        self.practice_loop = practice_loop.filter(|_| enabled);
    }

    pub fn set_autoplay(&mut self, enabled: bool) {
        self.autoplay = enabled;
        self.unrankable = enabled || self.practice_loop.is_some();
    }

    /// Whether nothing of this run may reach a leaderboard.
    pub fn is_unrankable(&self) -> bool {
        self.unrankable || self.replay_input.is_some()
    }

    pub fn is_autoplay(&self) -> bool {
        self.autoplay
    }

    pub fn practice_loop(&self) -> Option<PracticeLoop> {
        self.practice_loop
    }

    pub fn active_map(&self) -> Option<&BeatMap> {
        self.map.as_ref()
    }

    pub fn slices(&self) -> &[Slice] {
        &self.slices
    }

    pub fn is_processed(&self, index: usize) -> bool {
        self.key.get(index).is_some_and(|&key| self.processed[key])
    }

    /// The notes being held, `(lane, index into slices())`.
    pub fn holds(&self) -> &[(i32, usize)] {
        &self.active_holds
    }

    /// In a match the health gauge never ends a run.
    pub fn set_multiplayer(&mut self, value: bool) {
        self.in_multiplayer = value;
        self.survive = value;
    }

    /// Prepares the chart under the settings' modifiers. With `preloaded` false the track is asked for too.
    pub fn load_map(&mut self, map: BeatMap, env: &mut Env, preloaded: bool) {
        self.moved = None;
        let mut slices = prepare_chart(&map, &env.settings.modifiers);
        slices.sort_by(|a, b| a.time.partial_cmp(&b.time).unwrap_or(std::cmp::Ordering::Equal));
        let mut first = BTreeMap::new();
        self.key = slices.iter().enumerate().map(|(i, s)| *first.entry(s.id.as_str()).or_insert(i)).collect();
        self.processed = vec![false; slices.len()];
        let holds = slices.iter().filter(|s| is_releasable(s)).count() as u32;
        self.total_notes = scorable_note_count(&slices) + holds;
        self.slices = slices;
        self.song_id.clone_from(&map.id);

        self.reset_run(env, None);
        env.run.song_id.clone_from(&map.id);
        if !preloaded {
            env.fx.push(Effect::Tape(Command::Load(map.audio_url.clone())));
        }
        env.fx.push(Effect::Tape(Command::Rate(self.speed)));
        for file in hit_sound_preload_list(&env.settings.hit_sound) {
            env.fx.push(Effect::Tape(Command::Ready(self.sample_url(file))));
        }
        self.map = Some(map);
    }

    fn sample_url(&self, id: &str) -> String {
        [self.asset_base.as_str(), &hit_sound_path(id)].concat()
    }

    fn next_hit_sample(&mut self, setting: &str) -> Option<String> {
        if setting == RANDOM_HIT_SOUND_ID {
            let dice = &mut self.dice;
            let ids = hit_sound_sample_ids();
            self.last_hit_sample = pick_hit_sound(&ids, self.last_hit_sample, || kit::js::mulberry32(dice))
                .and_then(|picked| ids.iter().copied().find(|id| *id == picked));
            return self.last_hit_sample.map(str::to_owned);
        }
        (!setting.is_empty() && setting != DEFAULT_HIT_SOUND_ID).then(|| setting.to_owned())
    }

    /// Clears the run. `starting_health` is a course's carried gauge.
    pub fn reset(&mut self, env: &mut Env, starting_health: Option<f64>) {
        self.moved = None;
        self.reset_run(env, starting_health);
    }

    fn reset_run(&mut self, env: &mut Env, starting_health: Option<f64>) {
        self.processed.fill(false);
        self.active_holds.clear();
        self.hold_billed_to.clear();
        self.hold_credit = 0.0;
        self.last_input_time.clear();
        self.feedback.clear();
        self.cursor = 0;
        self.score = 0.0;
        self.combo = 0;
        self.max_combo = 0;
        self.notes_resolved = 0;
        self.hit_points = 0.0;
        self.finished = false;
        self.last_report_at = 0.0;
        self.judgements = Judgements::default();
        self.health = starting_health.filter(|h| h.is_finite()).map_or(HEALTH_MAX, |h| h.clamp(0.0, HEALTH_MAX));
        self.gauge_broken = false;
        self.failed = false;
        self.fail_reason = None;
        self.offset_count = 0;
        self.offset_mean = 0.0;
        self.offset_m2 = 0.0;
        self.offsets.fill(0.0);
        self.offset_times.fill(0.0);
        self.offset_head = 0;
        self.combo_break = None;
        self.last_milestone = 0;
        self.combo_milestone = None;
        self.recorded.clear();
        self.replay_truncated = false;
        self.replay_cursor = 0;
        for slice in &mut self.slices {
            slice.hit = Some(false);
            slice.hit_time = None;
        }

        let speed = env.settings.modifiers.speed;
        self.speed = if speed == 0.0 || speed.is_nan() { 1.0 } else { speed };
        env.run.score = 0.0;
        env.run.combo = 0;
        env.run.multiplier = self.speed;
        env.run.max_combo = 0;
        env.run.accuracy = 0.0;
        env.run.is_paused = false;

        self.stop(env);
        env.fx.push(Effect::Tape(Command::Rate(self.speed)));
    }

    fn stop(&mut self, env: &mut Env) {
        env.fx.push(Effect::Tape(Command::Stop));
        self.moved = Some((0.0, 0.0));
    }

    /// Begins, after `LEAD_IN_SECONDS` of runway.
    pub fn start(&mut self, env: &mut Env) {
        self.moved = None;
        env.fx.push(Effect::Tape(Command::Rate(self.speed)));
        env.fx.push(Effect::Tape(Command::Play(LEAD_IN_SECONDS)));
    }

    pub fn pause(&mut self, env: &mut Env) {
        env.fx.push(Effect::Tape(Command::Pause));
        env.run.is_paused = true;
    }

    pub fn resume(&mut self, env: &mut Env) {
        if env.run.status == GameStatus::Playing {
            env.fx.push(Effect::Tape(Command::Play(0.0)));
            env.run.is_paused = false;
        }
    }

    fn seek_tape(&mut self, env: &mut Env, target: f64) {
        env.fx.push(Effect::Tape(Command::Seek(target)));
        let duration = env.music.duration;
        let at = 0.0f64.max(target.min(if duration > 0.0 { duration } else { target }));
        self.moved = Some((at, at));
    }

    /// Jumps to a point of the song; what is passed is done with, unjudged.
    pub fn seek(&mut self, env: &mut Env, seconds: f64) {
        self.moved = None;
        let target = seconds.max(0.0);
        self.seek_tape(env, target);
        let miss_window = miss_window(env.settings);
        for i in self.cursor..self.slices.len() {
            if self.slices[i].time >= target - miss_window {
                break;
            }
            self.processed[self.key[i]] = true;
            self.cursor = i + 1;
        }
    }

    /// Practice's rewind: what is after is armed again.
    fn seek_back_to(&mut self, env: &mut Env, seconds: f64) {
        let target = seconds.max(0.0);
        self.seek_tape(env, target);
        let edge = target - miss_window(env.settings);
        let cursor = self.slices.iter().position(|s| s.time >= edge).unwrap_or(self.slices.len());
        for i in cursor..self.slices.len() {
            self.processed[self.key[i]] = false;
            self.slices[i].hit = Some(false);
            self.slices[i].hit_time = None;
        }
        self.cursor = cursor;
        self.combo = 0;
        self.active_holds.clear();
        self.hold_billed_to.clear();
        self.tick_scheduled_to = target;
    }

    /// Guide sounds, handed to the audio clock ahead of the playhead.
    fn schedule_ticks(&mut self, env: &mut Env, current_time: f64) {
        let horizon = current_time + TICK_LOOKAHEAD_SEC;
        if self.tick_scheduled_to >= horizon {
            return;
        }
        let from = self.tick_scheduled_to.max(current_time);
        let settings = env.settings;
        let rate = if self.speed == 0.0 { 1.0 } else { self.speed };
        let volume = settings.sfx_gain() * TICK_VOLUME_SCALE;
        let (heard, render) = self.moved.unwrap_or((env.music.at, env.music.render));
        // Scheduled on the render clock, which is ahead of what is heard.
        let render_time = current_time + (render - heard);
        let at = |track_time: f64| (track_time - render_time) / rate;

        if settings.metronome {
            let bpm = self.map.as_ref().map_or(0.0, |map| map.bpm);
            let beat = 60.0 / if bpm > 0.0 { bpm } else { 120.0 };
            let mut t = (from / beat).ceil() * beat;
            while t < horizon {
                if at(t) >= 0.0 {
                    env.fx.push(Effect::Sound(tick(Wave::Square, TICK_FREQ_BEAT, 0.03, volume, at(t))));
                }
                t += beat;
            }
        }
        if settings.assist_tick {
            for slice in &self.slices[self.cursor..] {
                if slice.time >= horizon {
                    break;
                }
                if slice.time < from || slice.kind == SliceType::Bomb || at(slice.time) < 0.0 {
                    continue;
                }
                env.fx.push(Effect::Sound(tick(Wave::Triangle, TICK_FREQ_NOTE, 0.02, volume, at(slice.time))));
            }
        }
        self.tick_scheduled_to = horizon;
    }

    /// The playback position the judge uses: what is heard, less the player's two offsets, which add up. A replay's
    /// is the viewer's, with neither.
    pub fn position(&self, settings: &Settings, music: &Music) -> f64 {
        if self.replay_input.is_some() {
            return self.replay_time;
        }
        let offset_seconds = (settings.audio_offset + settings.input_offset) / 1000.0;
        self.moved.map_or(music.at, |moved| moved.0) - offset_seconds
    }

    fn run_multiplier(&self, settings: &Settings) -> f64 {
        calculate_score_multiplier(&settings.modifiers, self.gauge_broken)
    }

    /// A SWITCH note's lane at a moment.
    pub fn effective_lane(&self, slice: &Slice, current_time: f64) -> i32 {
        if slice.kind != SliceType::Switch {
            return slice.lane;
        }
        let lead_time = 0.8 / self.speed;
        if current_time >= slice.time - lead_time { i32::from(slice.lane == 0) } else { slice.lane }
    }

    /// Once a frame.
    pub fn update(&mut self, env: &mut Env) {
        self.moved = None;
        self.step(env);
    }

    fn step(&mut self, env: &mut Env) {
        if (env.run.status != GameStatus::Playing && self.replay_input.is_none()) || env.run.is_paused {
            return;
        }
        let current_time = self.position(env.settings, env.music);
        let duration = env.music.duration;

        if !self.finished && duration > 0.0 && current_time >= duration {
            self.finished = true;
            self.set_finished(env);
            self.stop(env);
            if self.in_multiplayer {
                self.publish(env, true);
            }
            return;
        }
        if self.slices.is_empty() {
            return;
        }

        // Before the holds and the sweep: a logged input must find its note.
        if self.replay_input.is_some() {
            self.step_replay(env, current_time);
        }
        if let Some(practice) = self.practice_loop
            && current_time >= practice.end
        {
            self.seek_back_to(env, practice.start);
            return;
        }
        if env.settings.metronome || env.settings.assist_tick {
            self.schedule_ticks(env, current_time);
        }

        if self.autoplay {
            let mut i = self.cursor;
            while i < self.slices.len() {
                if self.slices[i].time > current_time {
                    break;
                }
                if !self.processed[self.key[i]] {
                    if self.slices[i].kind == SliceType::Bomb {
                        self.processed[self.key[i]] = true;
                    } else {
                        let lane = self.slices[i].lane;
                        self.resolve(env, i, HitResult::Marvelous, lane, Some(0.0));
                    }
                }
                i += 1;
            }
        }

        let score_multiplier = self.run_multiplier(env.settings);
        let miss_window = miss_window(env.settings);

        // Holds accrue per second of audio and run out past the release window.
        let held = self.active_holds.clone();
        for (lane, index) in held {
            let slice = &self.slices[index];
            let hold_end = slice.time + slice.duration.unwrap_or(0.0);
            if current_time > hold_end + BAD_WINDOW * release_timing_scale(env.settings) {
                self.drop_hold(lane);
                self.notes_resolved += 1;
                self.hit_points += accuracy_weight(HitResult::Miss);
                self.judgements.miss += 1;
                self.break_combo(env.now);
                self.push_feedback(env, "MISS", lane, judgement_color(HitResult::Miss), None);
                self.apply_health(env, HitResult::Miss);
                self.check_fail_conditions(env, HitResult::Miss);
                self.commit(env);
            } else if current_time < hold_end {
                let billed_to = get(&self.hold_billed_to, lane).unwrap_or(current_time);
                // A stall does not pay out.
                let dt = 0.0f64.max(current_time - billed_to).min(HOLD_TICK_MAX_STEP_SEC);
                set(&mut self.hold_billed_to, lane, current_time);
                self.hold_credit += HOLD_TICK_POINTS_PER_SECOND * dt * f64::from(self.combo.max(1)) * score_multiplier;
                let whole = self.hold_credit.floor();
                if whole > 0.0 {
                    self.score += whole;
                    self.hold_credit -= whole;
                }
            }
        }

        // The sweep of what has expired; the cursor only goes forward.
        while self.cursor < self.slices.len() {
            let i = self.cursor;
            if self.slices[i].time + miss_window >= current_time {
                break;
            }
            if !self.processed[self.key[i]] {
                if self.slices[i].kind == SliceType::Bomb {
                    // A bomb left alone is a bomb dodged.
                    self.processed[self.key[i]] = true;
                } else {
                    let lane = self.slices[i].lane;
                    self.resolve(env, i, HitResult::Miss, lane, None);
                }
            }
            self.cursor += 1;
        }

        if self.in_multiplayer {
            self.publish(env, false);
        }
    }

    /// A press. `press_time` is the event's own `timeStamp` (`cx.pressed`): the judge takes back the time the page took
    /// to hear of it.
    pub fn submit_input(&mut self, env: &mut Env, lane: i32, press_time: Option<f64>) {
        self.moved = None;
        if env.run.is_paused {
            return;
        }
        // One press must never resolve two notes.
        let now = env.now;
        if now - get(&self.last_input_time, lane).unwrap_or(0.0) < INPUT_COOLDOWN_MS {
            return;
        }
        set(&mut self.last_input_time, lane, now);
        if self.map.is_none() {
            return;
        }

        let current_time = self.position(env.settings, env.music) - dispatch_delay_seconds(press_time, now);
        let targeted = self.targeted_slice(env.settings, env.music, lane);
        let window = miss_window(env.settings);
        let Some(index) = targeted.filter(|&i| (self.slices[i].time - current_time).abs() <= window) else {
            // A ghost tap: the combo goes, accuracy stays.
            self.break_combo(env.now);
            self.push_feedback(env, "MISS", lane, judgement_color(HitResult::Miss), None);
            self.commit(env);
            return;
        };

        if self.slices[index].kind == SliceType::Bomb {
            self.processed[self.key[index]] = true;
            self.break_combo(env.now);
            self.score = 0.0f64.max(self.score - BOMB_PENALTY);
            self.push_feedback(env, "BOMB!", lane, "#ff0000", None);
            env.fx.push(Effect::Sound(sfx(150.0, 0.3, env.settings.sfx_gain())));
            self.drain_health(env, HEALTH_BOMB_DRAIN);
            self.commit(env);
            return;
        }

        let offset = current_time - self.slices[index].time;
        let result = judge(offset, timing_scale(&env.settings.modifiers));
        let lane = self.effective_lane(&self.slices[index], current_time);
        self.resolve(env, index, result, lane, Some(offset));
    }

    /// A hold let go.
    pub fn submit_release(&mut self, env: &mut Env, lane: i32) {
        self.moved = None;
        self.release(env, lane);
    }

    fn drop_hold(&mut self, lane: i32) {
        self.active_holds.retain(|(had, _)| *had != lane);
        self.hold_billed_to.retain(|(had, _)| *had != lane);
    }

    fn release(&mut self, env: &mut Env, lane: i32) {
        let Some(index) = get(&self.active_holds, lane) else { return };
        self.drop_hold(lane);
        let current_time = self.position(env.settings, env.music);
        let held = &self.slices[index];
        let hold_end = held.time + held.duration.unwrap_or(0.0);
        let score_multiplier = self.run_multiplier(env.settings);

        let offset = current_time - hold_end;
        let result = judge(offset, release_timing_scale(env.settings));
        self.notes_resolved += 1;
        self.hit_points += accuracy_weight(result);
        self.judgements.count(result);
        self.score += points_for(result, self.combo, score_multiplier);
        if matches!(result, HitResult::Miss | HitResult::Bad) {
            self.break_combo(env.now);
        }
        self.push_feedback(env, result.word(), lane, judgement_color(result), Some(offset));
        self.check_fail_conditions(env, result);
        self.feedback_haptic(env, result);
        self.commit(env);
    }

    /// The note a press in this lane would resolve, which the canvas glows.
    pub fn targeted_slice(&self, settings: &Settings, music: &Music, lane: i32) -> Option<usize> {
        if self.slices.is_empty() {
            return None;
        }
        let current_time = self.position(settings, music);
        let miss_window = miss_window(settings);
        for (i, slice) in self.slices.iter().enumerate().skip(self.cursor) {
            if slice.time - current_time > miss_window {
                break;
            }
            if self.processed[self.key[i]] || slice.kind == SliceType::Silent {
                continue;
            }
            if current_time > slice.time + miss_window {
                continue;
            }
            if slice.kind == SliceType::Bomb && current_time > slice.time {
                continue;
            }
            // A SWITCH note is targeted where it will arrive.
            let slice_lane = if slice.kind == SliceType::Switch {
                i32::from(slice.lane == 0)
            } else {
                self.effective_lane(slice, current_time)
            };
            if slice_lane == lane {
                return Some(i);
            }
        }
        None
    }

    pub fn state(&self, music: &Music) -> State {
        State {
            notes_resolved: self.notes_resolved,
            total_notes: self.total_notes,
            hit_points: self.hit_points,
            score: self.score,
            combo: self.combo,
            max_combo: self.max_combo,
            accuracy: accuracy_of(self.hit_points, self.notes_resolved),
            multiplier: self.speed,
            current_time: match self.replay_input {
                Some(_) => self.replay_time,
                None => self.moved.map_or(music.at, |moved| moved.0),
            },
            health: self.health,
            gauge_broken: self.gauge_broken,
            failed: self.failed,
            is_full_combo: self.is_full_combo(),
            is_perfect: self.is_perfect(),
        }
    }

    fn resolve(&mut self, env: &mut Env, index: usize, result: HitResult, lane: i32, offset: Option<f64>) {
        self.processed[self.key[index]] = true;
        let slice = &mut self.slices[index];
        slice.hit = Some(result != HitResult::Miss);
        slice.hit_time = Some(env.now);
        let (kind, time) = (slice.kind, slice.time);
        let register = register_pitch(slice.sound.as_deref());

        let score_multiplier = self.run_multiplier(env.settings);
        self.notes_resolved += 1;
        self.hit_points += accuracy_weight(result);
        self.judgements.count(result);

        if matches!(result, HitResult::Miss | HitResult::Bad) {
            self.break_combo(env.now);
        } else {
            self.combo += 1;
            self.max_combo = self.max_combo.max(self.combo);
            if COMBO_MILESTONES.contains(&self.combo) && self.combo != self.last_milestone {
                self.last_milestone = self.combo;
                self.combo_milestone = Some(Milestone { value: self.combo, at: env.now });
            }
        }

        if result != HitResult::Miss {
            self.score += points_for(result, self.combo, score_multiplier);
            if kind == SliceType::Long {
                set(&mut self.active_holds, lane, index);
                let now = self.position(env.settings, env.music);
                set(&mut self.hold_billed_to, lane, now);
            }
            let volume = env.settings.sfx_gain();
            let sample = self.next_hit_sample(&env.settings.hit_sound);
            let clean = matches!(result, HitResult::Marvelous | HitResult::Perfect);
            env.fx.push(match sample {
                Some(sample) => Effect::Tape(Command::Sample {
                    url: self.sample_url(&sample),
                    gain: volume.clamp(0.0, 1.0),
                    rate: (if clean { 1.0 } else { 0.85 }) * register,
                    instead: Some(Box::new(sfx(880.0, 0.1, volume))),
                }),
                None => Effect::Sound(sfx((if clean { 880.0 } else { 440.0 }) * register, 0.1, volume)),
            });
        }

        let measured = offset;
        let offset = offset.unwrap_or_else(|| self.position(env.settings, env.music) - time);
        if result != HitResult::Miss {
            self.record_offset(offset, env.now);
        }
        // A miss is logged at its note's own time, a hit at the moment of the press.
        self.record_replay(lane, result, if measured.is_none() { time } else { time + offset });
        self.push_feedback(env, result.word(), lane, judgement_color(result), Some(offset));
        // Last, so that the tally already has the note that ended the run.
        if result != HitResult::None {
            self.apply_health(env, result);
            self.check_fail_conditions(env, result);
            self.feedback_haptic(env, result);
        }
        self.commit(env);
    }

    fn break_combo(&mut self, now: f64) {
        let lost = self.combo;
        self.combo = 0;
        if lost >= COMBO_BREAK_THRESHOLD {
            let magnitude = 1.0f64.min(f64::from(lost) / COMBO_BREAK_FULL_INTENSITY);
            self.combo_break = Some(ComboBreak { at: now, magnitude });
        }
    }

    pub fn combo_break(&self) -> Option<ComboBreak> {
        self.combo_break
    }

    pub fn combo_milestone(&self) -> Option<Milestone> {
        self.combo_milestone
    }

    pub fn combo(&self) -> u32 {
        self.combo
    }

    pub fn health(&self) -> f64 {
        self.health
    }

    fn feedback_haptic(&self, env: &mut Env, result: HitResult) {
        if self.replay_input.is_some() {
            return;
        }
        if let Some(strength) = self.haptics {
            env.fx.push(Effect::Vibrate((haptic_ms(result) * strength + 0.5).floor() as u32));
        }
    }

    fn apply_health(&mut self, env: &mut Env, result: HitResult) {
        self.drain_health(env, -health_delta(result));
    }

    fn drain_health(&mut self, env: &mut Env, amount: f64) {
        if !env.settings.modifiers.health_gauge {
            return;
        }
        self.health = 0.0f64.max(HEALTH_MAX.min(self.health - amount));
        if self.health > 0.0 {
            return;
        }
        self.gauge_broken = true;
        self.fail(env, FailReason::Health);
    }

    fn fail(&mut self, env: &mut Env, reason: FailReason) {
        if self.survive || self.finished {
            return;
        }
        self.finished = true;
        self.failed = true;
        self.fail_reason = Some(reason);
        self.stop(env);
        self.set_finished(env);
    }

    /// Not in a replay, which is watched from the library and leaves the screen alone.
    fn set_finished(&self, env: &mut Env) {
        if self.replay_input.is_none() {
            env.run.status = GameStatus::Finished;
            env.fx.push(Effect::Status(GameStatus::Finished));
        }
    }

    fn check_fail_conditions(&mut self, env: &mut Env, result: HitResult) {
        if env.settings.modifiers.is_perfectionist() && !matches!(result, HitResult::Marvelous | HitResult::Perfect) {
            self.fail(env, FailReason::Perfectionist);
        }
    }

    /// Welford's running mean and variance, and the last few as they are.
    fn record_offset(&mut self, offset_seconds: f64, now: f64) {
        if !offset_seconds.is_finite() {
            return;
        }
        self.offset_count += 1;
        let delta = offset_seconds - self.offset_mean;
        self.offset_mean += delta / f64::from(self.offset_count);
        self.offset_m2 += delta * (offset_seconds - self.offset_mean);
        self.offsets[self.offset_head] = offset_seconds as f32;
        self.offset_times[self.offset_head] = now as f32;
        self.offset_head = (self.offset_head + 1) % OFFSET_RING_SIZE;
    }

    /// None below `MIN_TIMING_SAMPLES` hits.
    pub fn timing_summary(&self) -> Option<TimingSummary> {
        (self.offset_count >= MIN_TIMING_SAMPLES).then(|| self.timing_stats())
    }

    pub fn timing_stats(&self) -> TimingSummary {
        let count = f64::from(self.offset_count);
        let some = self.offset_count > 0;
        TimingSummary {
            samples: self.offset_count,
            mean_ms: if some { self.offset_mean * 1000.0 } else { 0.0 },
            std_dev_ms: if some { (self.offset_m2 / count).max(0.0).sqrt() * 1000.0 } else { 0.0 },
        }
    }

    /// The last hits' signed seconds and when they were; a time of 0 was never written.
    pub fn recent_offsets(&self) -> (&[f32; OFFSET_RING_SIZE], &[f32; OFFSET_RING_SIZE]) {
        (&self.offsets, &self.offset_times)
    }

    pub fn timing_scale(&self, settings: &Settings) -> f64 {
        timing_scale(&settings.modifiers)
    }

    /// Times that go back are flattened, and are within an hour.
    fn record_replay(&mut self, lane: i32, result: HitResult, at_seconds: f64) {
        if self.replay_input.is_some() {
            return;
        }
        let Some(judgment) = judgment_of(result) else { return };
        if self.recorded.len() >= REPLAY_MAX_INPUTS {
            self.replay_truncated = true;
            return;
        }
        let bounded = if at_seconds > 0.0 { at_seconds.min(3600.0) } else { 0.0 };
        let ms = (bounded * 1000.0 + 0.5).floor();
        let previous = self.recorded.last().map_or(0.0, |input| input.t);
        let lane = Some(lane.clamp(0, 7));
        self.recorded.push(ReplayInput { t: ms.max(previous), lane, judgment });
    }

    /// How many the log holds, and whether it is full.
    pub fn replay_stats(&self) -> (usize, bool) {
        (self.recorded.len(), self.replay_truncated)
    }

    pub fn replay_log(&self) -> &[ReplayInput] {
        &self.recorded
    }

    /// What is stored with a personal best; None when there is nothing.
    pub fn replay(&self, settings: &Settings) -> Option<Replay> {
        if self.recorded.is_empty() || self.song_id.is_empty() {
            return None;
        }
        Some(Replay {
            track: self.song_id.clone(),
            seed: Some(replay_seed(&self.song_id, &settings.modifiers)),
            mods: Some(replay_mods(&settings.modifiers)),
            inputs: self.recorded.clone(),
        })
    }

    /// The log becomes the input device. The chart must be loaded under the replay's modifiers first.
    pub fn load_replay(&mut self, inputs: Vec<ReplayInput>) {
        self.replay_input = Some(inputs);
        self.replay_cursor = 0;
        self.replay_time = 0.0;
    }

    pub fn is_replay(&self) -> bool {
        self.replay_input.is_some()
    }

    /// Plays on to `seconds`; never back.
    pub fn advance_replay(&mut self, env: &mut Env, seconds: f64) {
        self.moved = None;
        if self.replay_input.is_none() {
            return;
        }
        self.replay_time = self.replay_time.max(seconds);
        self.step(env);
    }

    /// Scrubs, by playing again from the start.
    pub fn seek_replay(&mut self, env: &mut Env, seconds: f64) {
        self.moved = None;
        let Some(log) = self.replay_input.as_ref() else { return };
        let target = seconds.max(0.0);
        let times: Vec<f64> = log.iter().map(|input| input.t / 1000.0).take_while(|at| *at <= target).collect();
        let was_paused = env.run.is_paused;
        self.reset_run(env, None);
        self.replay_cursor = 0;
        self.replay_time = 0.0;
        env.run.is_paused = false;
        for at in times {
            self.replay_time = at;
            self.step(env);
        }
        self.replay_time = target;
        self.step(env);
        if was_paused {
            env.run.is_paused = true;
        }
    }

    pub fn replay_time(&self) -> f64 {
        self.replay_time
    }

    /// Everything the log says happened by `now`. A release is not logged: a hold is let go at its end.
    fn step_replay(&mut self, env: &mut Env, now: f64) {
        for (lane, index) in self.active_holds.clone() {
            let slice = &self.slices[index];
            if now >= slice.time + slice.duration.unwrap_or(0.0) {
                self.release(env, lane);
            }
        }
        while let Some(&input) = self.replay_input.as_ref().and_then(|log| log.get(self.replay_cursor)) {
            let at = input.t / 1000.0;
            if at > now {
                break;
            }
            self.replay_cursor += 1;
            let lane = input.lane.unwrap_or(0);
            // No note under it: the log and the chart disagree, and nothing is invented.
            let Some(index) = self.targeted_slice(env.settings, env.music, lane) else { continue };
            let offset = at - self.slices[index].time;
            self.resolve(env, index, hit_result_of(input.judgment), lane, Some(offset));
        }
    }

    /// Nothing missed and nothing BAD.
    pub fn is_full_combo(&self) -> bool {
        self.judgements.miss == 0 && self.judgements.bad == 0
    }

    pub fn is_perfect(&self) -> bool {
        self.notes_resolved > 0 && self.judgements.marvelous == self.notes_resolved
    }

    pub fn run_stats(&self) -> RunStats {
        RunStats {
            score: self.score,
            max_combo: self.max_combo,
            accuracy: accuracy_of(self.hit_points, self.notes_resolved),
            notes_resolved: self.notes_resolved,
            judgements: self.judgements,
            health: self.health,
            gauge_broken: self.gauge_broken,
            failed: self.failed,
            fail_reason: self.fail_reason,
            is_full_combo: self.is_full_combo(),
            is_perfect: self.is_perfect(),
        }
    }

    fn push_feedback(
        &mut self,
        env: &mut Env,
        text: &'static str,
        lane: i32,
        color: &'static str,
        offset: Option<f64>,
    ) {
        // A popup the player hid costs nothing; "BOMB!" is no judgement and is never hidden.
        if let Some(rank) = JUDGEMENT_ORDER.iter().position(|j| j.word() == text) {
            let floor = JUDGEMENT_ORDER.iter().position(|j| j.word() == env.settings.show_judgements_below);
            if floor.is_some_and(|floor| rank < floor) {
                return;
            }
        }
        self.feedback.push(Feedback { id: self.feedback_id, text, lane, time: env.now, color, offset });
        self.feedback_id += 1;
        if self.feedback.len() > 20 {
            self.feedback.remove(0);
        }
    }

    /// Into the store the HUD reads.
    fn commit(&self, env: &mut Env) {
        env.run.score = self.score;
        env.run.combo = self.combo;
        env.run.multiplier = self.speed;
        env.run.accuracy = accuracy_of(self.hit_points, self.notes_resolved);
        env.run.max_combo = self.max_combo;
    }

    fn publish(&mut self, env: &mut Env, last: bool) {
        if !last && env.now - self.last_report_at < SCORE_REPORT_INTERVAL_MS {
            return;
        }
        self.last_report_at = env.now;
        let report = ScoreReport {
            score: self.score,
            combo: self.combo,
            max_combo: self.max_combo,
            accuracy: accuracy_of(self.hit_points, self.notes_resolved),
            health: self.health,
        };
        env.fx.push(if last { Effect::Finish(report) } else { Effect::Score(report) });
    }
}

/// Whether a note's release is judged too.
fn is_releasable(slice: &Slice) -> bool {
    slice.kind == SliceType::Long && slice.duration.is_some_and(|d| d != 0.0 && !d.is_nan())
}

/// How far off a press can be and still aim at something.
fn miss_window(settings: &Settings) -> f64 {
    BAD_WINDOW * timing_scale(&settings.modifiers)
}

fn release_timing_scale(settings: &Settings) -> f64 {
    timing_scale(&settings.modifiers) * RELEASE_WINDOW_SCALE
}

/// How long ago the press was, seconds: from 0 to `MAX_INPUT_DISPATCH_SEC`.
fn dispatch_delay_seconds(press_time: Option<f64>, now: f64) -> f64 {
    let Some(press_time) = press_time.filter(|t| t.is_finite()) else { return 0.0 };
    let delay_ms = now - press_time;
    // NaN too.
    #[allow(clippy::neg_cmp_op_on_partial_ord)]
    if !(delay_ms > 0.0) {
        return 0.0;
    }
    delay_ms.min(MAX_INPUT_DISPATCH_SEC * 1000.0) / 1000.0
}

/// `AudioManager.playSfX`, which plays a sine whatever it is asked for.
pub fn sfx(freq: f64, duration: f64, volume: f64) -> Sound {
    Sound {
        wave: Wave::Sine,
        at: 0.0,
        secs: duration,
        pitch: vec![(0.0, freq * 1.2, To::Set), (0.02, freq, To::Curve)],
        gain: vec![(0.0, 0.0, To::Set), (0.005, volume, To::Line), (duration, 0.01, To::Curve)],
        filter: None,
    }
}

/// `AudioManager.scheduleSfx`: `at` seconds from now.
pub fn tick(wave: Wave, freq: f64, duration: f64, volume: f64, at: f64) -> Sound {
    Sound {
        wave,
        at,
        secs: duration + 0.02,
        pitch: vec![(0.0, freq, To::Set)],
        gain: vec![(0.0, 0.0, To::Set), (0.004, volume, To::Line), (duration, 0.0001, To::Curve)],
        filter: None,
    }
}
