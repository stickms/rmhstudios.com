//! Watching a run (`ReplayViewer.tsx`). Playback is the game: the same judge is given the recorded presses instead of
//! a keyboard, so the score comes out as it did. It only draws, and takes no input of its own.
//!
//! The track is the clock until the reader seeks: the judge's state is then played again up to there, the sound stops,
//! and playback goes on silently by the page's clock until a restart.

use kit::json::Raw;
use kit::tape::{Command, Music, Track};
use kit::{Cx, Html, act, html, number, use_t};
use serde::{Deserialize, Serialize};

use super::super::{Msg as Root, Shared};
use super::parts;
use crate::engine::artist::encode_uri_component;
use crate::engine::game::{Effect, Env, GameEngine};
use crate::engine::replay::{Replay, mods_from_replay};
use crate::engine::settings::{RunState, Settings};
use crate::engine::types::SliceSong;

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Close,
    Toggle,
    Restart,
    Scrub(String),
    #[serde(skip)]
    Got(String, Option<Box<Answered>>),
    #[serde(skip)]
    Song(String, Option<Box<SliceSong>>),
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Author {
    name: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Answered {
    version_match: bool,
    duration_ms: f64,
    author: Author,
    data: Option<Raw>,
}

#[derive(Clone, Copy)]
enum Fault {
    Replay,
    Song,
}

pub struct Viewer {
    id: String,
    replay: Option<Box<Answered>>,
    log: Option<Replay>,
    error: Option<Fault>,
    ready: bool,
    /// The chart is in the judge and its track was asked for.
    loading: bool,
    playing: bool,
    /// The sound was dropped by a seek.
    audio_lost: bool,
    position: f64,
    score: f64,
    combo: u32,
    accuracy: f64,
    /// Where the silent clock was set, in seconds, and when, on `cx.now`.
    since: (f64, f64),
    now: f64,
    engine: Box<GameEngine>,
    /// The judge's own settings and run: the reader's are not touched.
    settings: Settings,
    run: RunState,
}

fn wrap(msg: Msg) -> Root {
    Root::Boards(super::Msg::Replay(msg))
}

/// Hands on what the judge wants done. While it is played again for a seek, nothing is heard.
fn carry(fx: Vec<Effect>, quiet: bool, cx: &mut Cx<Root>) {
    for effect in fx {
        match effect {
            Effect::Tape(Command::Sample { .. }) | Effect::Sound(_) if quiet => {}
            Effect::Tape(command) => cx.tape(command),
            Effect::Sound(sound) => cx.play(vec![sound]),
            Effect::Vibrate(_) | Effect::Status(_) | Effect::Score(_) | Effect::Finish(_) => {}
        }
    }
}

impl Viewer {
    pub fn open(id: String, cx: &mut Cx<Root>) -> Self {
        let asked = id.clone();
        cx.get(&["/api/slice-it/replay/", &encode_uri_component(&id)].concat(), move |answer| {
            wrap(Msg::Got(asked, answer.found::<Answered>().map(Box::new)))
        });
        Self {
            id,
            replay: None,
            log: None,
            error: None,
            ready: false,
            loading: false,
            playing: false,
            audio_lost: false,
            position: 0.0,
            score: 0.0,
            combo: 0,
            accuracy: 0.0,
            since: (0.0, 0.0),
            now: cx.now,
            engine: Box::new(GameEngine::new()),
            settings: Settings::default(),
            run: RunState::default(),
        }
    }

    pub fn close(self, cx: &mut Cx<Root>) {
        cx.tape(Command::Stop);
    }

    pub fn moving(&self) -> bool {
        self.ready && self.playing
    }

    fn duration(&self) -> f64 {
        self.replay.as_ref().map_or(0.0, |replay| replay.duration_ms / 1000.0)
    }

    /// One call of the judge.
    fn judge(&mut self, quiet: bool, cx: &mut Cx<Root>, call: impl FnOnce(&mut GameEngine, &mut Env)) {
        let mut fx = Vec::new();
        let mut env = Env { settings: &self.settings, run: &mut self.run, music: &cx.music, now: cx.now, fx: &mut fx };
        call(&mut self.engine, &mut env);
        carry(fx, quiet, cx);
    }

    fn read(&mut self) {
        // A replay's time is the judge's own, whatever the sound says.
        let state = self.engine.state(&Music::default());
        self.position = state.current_time;
        self.score = state.score;
        self.combo = state.combo;
        self.accuracy = state.accuracy;
    }
}

/// The settings the judge plays a replay under: the reader's sounds, the run's modifiers.
fn settings_for(shared: &Shared, replay: &Replay) -> Settings {
    let own = &shared.settings;
    Settings {
        volume: own.volume,
        music_volume: own.music_volume,
        sfx_volume: own.sfx_volume,
        hit_sound: own.hit_sound.clone(),
        modifiers: mods_from_replay(replay.mods.as_ref()),
        ..Settings::default()
    }
}

pub fn update(viewer: &mut Viewer, shared: &Shared, msg: Msg, cx: &mut Cx<Root>) {
    viewer.now = cx.now;
    match msg {
        Msg::Got(id, answered) if id == viewer.id => {
            let Some(answered) = answered else {
                viewer.error = Some(Fault::Replay);
                return;
            };
            viewer.log = answered.data.as_ref().and_then(|data| kit::json::read::<Replay>(&data.0));
            let track = viewer.log.as_ref().filter(|_| answered.version_match).map(|log| log.track.clone());
            viewer.replay = Some(answered);
            if let Some(track) = track {
                cx.get(&["/api/slice-it/songs/", &encode_uri_component(&track)].concat(), move |answer| {
                    wrap(Msg::Song(id, answer.found::<SliceSong>().map(Box::new)))
                });
            }
        }
        Msg::Song(id, song) if id == viewer.id => {
            let Some(log) = &viewer.log else { return };
            let Some((song, mut map)) = song.and_then(|song| song.analysis_data.clone().map(|map| (song, map))) else {
                viewer.error = Some(Fault::Song);
                return;
            };
            map.id.clone_from(&log.track);
            map.audio_url.clone_from(&song.audio_url);
            viewer.settings = settings_for(shared, log);
            viewer.engine.asset_base = shared.asset("");
            viewer.engine.haptics = None;
            viewer.loading = true;
            cx.tape(Command::Volume(viewer.settings.music_gain()));
            viewer.judge(false, cx, |engine, env| engine.load_map(map, env, false));
        }
        Msg::Toggle if viewer.ready => {
            viewer.playing = !viewer.playing;
            viewer.run.is_paused = !viewer.playing;
            if viewer.playing {
                viewer.since = (viewer.engine.replay_time(), cx.now);
                if !viewer.audio_lost {
                    cx.tape(Command::Play(0.0));
                }
            } else if !viewer.audio_lost {
                cx.tape(Command::Pause);
            }
        }
        Msg::Scrub(to) if viewer.ready => {
            let Ok(seconds) = to.parse::<f64>() else { return };
            // The sound cannot follow.
            if !viewer.audio_lost {
                cx.tape(Command::Stop);
                viewer.audio_lost = true;
            }
            viewer.run.is_paused = !viewer.playing;
            viewer.judge(true, cx, |engine, env| engine.seek_replay(env, seconds));
            viewer.since = (seconds, cx.now);
            viewer.read();
            viewer.position = seconds;
        }
        Msg::Restart if viewer.ready => {
            viewer.playing = false;
            viewer.run.is_paused = true;
            viewer.judge(true, cx, |engine, env| engine.seek_replay(env, 0.0));
            // From the top is the one place the sound can be had again.
            cx.tape(Command::Stop);
            viewer.audio_lost = false;
            viewer.since = (0.0, cx.now);
            viewer.read();
            viewer.position = 0.0;
        }
        _ => {}
    }
}

/// The track asked for is there, or is not to be had.
pub fn loaded(viewer: &mut Viewer, cx: &mut Cx<Root>) {
    if !viewer.loading {
        return;
    }
    match cx.music.track {
        Track::Ready => {
            viewer.loading = false;
            if let Some(log) = &viewer.log {
                viewer.engine.load_replay(log.inputs.clone());
                viewer.run.is_paused = true;
                viewer.ready = true;
            }
        }
        Track::Failed => {
            viewer.loading = false;
            viewer.error = Some(Fault::Song);
        }
        _ => {}
    }
}

pub fn frame(viewer: &mut Viewer, cx: &mut Cx<Root>) {
    viewer.now = cx.now;
    if !viewer.moving() {
        return;
    }
    let at = if viewer.audio_lost {
        let speed = viewer.settings.modifiers.speed;
        viewer.since.0 + (cx.now - viewer.since.1) / 1000.0 * if speed > 0.0 { speed } else { 1.0 }
    } else {
        cx.music.at
    };
    viewer.judge(false, cx, |engine, env| engine.advance_replay(env, at));
    viewer.read();
    if viewer.duration() > 0.0 && viewer.position >= viewer.duration() {
        viewer.playing = false;
    }
}

/// `formatClockSeconds`.
fn clock(seconds: f64) -> String {
    let s = seconds.floor().max(0.0) as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

pub fn view(viewer: &Viewer) -> Html {
    let t = use_t("r-slice-it");
    html! {
        div data-key="replay-shade" class="fixed inset-0 z-100 bg-black/50" data-do=(act(&wrap(Msg::Close))) {}
        div data-key="replay" role="dialog" aria-modal="true" aria-label=(t.s("replay-title", "Replay"))
            class="slice-theme bg-slice-bg fixed left-1/2 top-1/2 z-100 w-[min(48rem,92vw)] -translate-x-1/2 -translate-y-1/2 rounded-2xl" {
            (body(viewer))
        }
    }
}

fn body(viewer: &Viewer) -> Html {
    let t = use_t("r-slice-it");
    let old = viewer.replay.as_ref().is_some_and(|replay| !replay.version_match);
    if viewer.error.is_some() || old {
        return html! {
            div class="p-6 text-center text-slice-text-muted arrive" {
                @if viewer.error.is_some() {
                    (t.s("replay-load-failed", "This replay could not be loaded."))
                } @else {
                    (t.s("replay-version-mismatch", "This replay was recorded on an older version of the game and can no longer be played back accurately."))
                }
            }
            // React leaves these two to Escape and the shade; a finger has a button.
            div class="flex justify-center pb-4" { (close()) }
        };
    }
    let duration = viewer.duration();
    let longest = duration.max(1.0);
    let name = viewer.replay.as_ref().and_then(|replay| replay.author.name.as_deref()).unwrap_or("…");
    let round = "neumorphic flex h-10 w-10 items-center justify-center rounded-full disabled:opacity-50 pointer-coarse:h-11 pointer-coarse:w-11";
    html! {
        div class="flex flex-col gap-3 p-4 text-slice-text" {
            div class="flex items-center justify-between gap-3" {
                div class="min-w-0" {
                    p class="truncate text-sm font-bold" { (t.with("replay-by", "Replay by {{name}}", &[("name", &name)])) }
                    p class="text-slice-text-muted text-xs tabular-nums" { (clock(viewer.position)) " / " (clock(duration)) }
                }
                div class="flex items-center gap-2" {
                    button type="button" class=(round) disabled[!viewer.ready] data-do=(act(&wrap(Msg::Toggle)))
                        aria-label=(if viewer.playing { t.s("replay-pause", "Pause replay") } else { t.s("replay-play", "Play replay") }) {
                        @if !viewer.ready { (parts::loader("h-4 w-4 animate-spin")) }
                        @else if viewer.playing { (parts::pause("h-4 w-4")) }
                        @else { (parts::play("h-4 w-4")) }
                    }
                    button type="button" class=(round) disabled[!viewer.ready] data-do=(act(&wrap(Msg::Restart)))
                        aria-label=(t.s("replay-restart", "Restart replay")) {
                        (parts::rotate_ccw("h-4 w-4"))
                    }
                    (close())
                }
            }
            canvas data-canvas width="720" height="220" class="neumorphic-inset w-full rounded-xl" aria-hidden="true" {}
            label class="flex items-center gap-3" {
                span class="sr-only" { (t.s("replay-seek", "Seek")) }
                input type="range" min="0" max=(longest) step="0.25" value=(viewer.position.min(longest))
                    disabled[!viewer.ready] class="w-full accent-blue-500"
                    data-input=(act(&wrap(Msg::Scrub("$value".into()))));
            }
            div class="flex items-center justify-between gap-4 text-xs tabular-nums" {
                span class="font-mono text-base font-bold text-blue-500" { (number(viewer.score)) }
                span { (t.with("replay-combo", "{{combo}}x combo", &[("combo", &viewer.combo)])) }
                span { (t.with("replay-accuracy", "{{pct}}% acc", &[("pct", &format!("{:.2}", viewer.accuracy * 100.0))])) }
            }
            @if viewer.audio_lost {
                p class="text-slice-text-muted flex items-center gap-1.5 text-[11px]" {
                    (parts::volume_x("h-3 w-3 shrink-0"))
                    (t.s("replay-audio-after-seek", "Audio stops after seeking — restart the replay to hear the track."))
                }
            }
        }
    }
}

fn close() -> Html {
    let t = use_t("r-slice-it");
    html! {
        button type="button" class="neumorphic rounded-full px-3 py-2 text-xs font-bold" data-do=(act(&wrap(Msg::Close))) {
            (t.s("replay-close", "Close"))
        }
    }
}

/// How far ahead of the hit line a note shows, in seconds of the chart.
#[cfg(target_arch = "wasm32")]
const APPROACH_SECONDS: f64 = 1.4;

/// Two lanes over the judge's own notes. False while there is nothing to draw.
#[cfg(target_arch = "wasm32")]
pub fn draw(viewer: &Viewer, on: &kit::browser::Canvas) -> bool {
    use std::f64::consts::TAU;

    use crate::engine::constants::SliceType;

    const BLUE: [&str; 2] = ["rgba(59,130,246,0.35)", "rgba(59,130,246,0.9)"];
    const PINK: [&str; 2] = ["rgba(244,114,182,0.35)", "rgba(244,114,182,0.9)"];

    if !viewer.ready {
        return false;
    }
    let Some(context) = on.flat() else { return true };
    // Drawn as React draws it, 720 by 220, and stretched to what the canvas is.
    let _ = context.scale(on.width / 720.0, on.height / 220.0);
    let (width, height) = (720.0, 220.0);
    let now = viewer.engine.replay_time();
    let lanes = [height * 0.34, height * 0.66];
    let lane_y = |lane: i32| if lane == 1 { lanes[1] } else { lanes[0] };
    let hit_x = width * 0.18;

    context.set_line_width(2.0);
    for (y, [line, dot]) in lanes.into_iter().zip([BLUE, PINK]) {
        context.set_stroke_style_str(line);
        context.begin_path();
        context.move_to(0.0, y);
        context.line_to(width, y);
        context.stroke();
        context.set_fill_style_str(dot);
        context.begin_path();
        let _ = context.arc(hit_x, y, 12.0, 0.0, TAU);
        context.fill();
    }

    for slice in viewer.engine.slices() {
        let delta = slice.time - now;
        if delta > APPROACH_SECONDS || delta < -0.35 || slice.kind == SliceType::Silent {
            continue;
        }
        let x = hit_x + delta / APPROACH_SECONDS * (width - hit_x);
        let lane = viewer.engine.effective_lane(slice, now);
        let y = lane_y(lane);
        if slice.kind == SliceType::Long
            && let Some(duration) = slice.duration.filter(|duration| *duration > 0.0)
        {
            let tail = (slice.time + duration - now).min(APPROACH_SECONDS);
            context.set_stroke_style_str("rgba(148,163,184,0.5)");
            context.set_line_width(10.0);
            context.begin_path();
            context.move_to(x, y);
            context.line_to(hit_x + tail / APPROACH_SECONDS * (width - hit_x), y);
            context.stroke();
        }
        let bomb = slice.kind == SliceType::Bomb;
        context.set_global_alpha(if slice.hit == Some(true) { 0.25 } else { 1.0 });
        context.set_fill_style_str(if bomb {
            "#f0f1f6"
        } else if lane == 0 {
            "#2db3f0"
        } else {
            "#f4509f"
        });
        context.begin_path();
        let _ = context.arc(x, y, if bomb { 9.0 } else { 11.0 }, 0.0, TAU);
        context.fill();
        context.set_global_alpha(1.0);
    }

    // The last judgement, in its lane.
    if let Some(feedback) = viewer.engine.feedback.last().filter(|feedback| viewer.now - feedback.time < 450.0) {
        context.set_fill_style_str(feedback.color);
        context.set_font("bold 20px system-ui, sans-serif");
        context.set_text_align("center");
        let _ = context.fill_text(feedback.text, hit_x + 70.0, lane_y(feedback.lane) - 20.0);
    }
    true
}
