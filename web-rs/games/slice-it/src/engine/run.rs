//! The pure parts of starting a run (`useStartRun.ts`) and of sending its score (`useSubmitScore.ts`).

use kit::json;
use serde::{Deserialize, Serialize};

use super::game::GameEngine;
use super::integrity::TimingSummary;
use super::miss_times::missed_times_ms;
use super::modifiers::unranked_reason;
use super::replay::Replay;
use super::settings::{GameStatus, PlayingChart, RunState, Settings};
use super::types::{BeatMap, Modifiers, Slice, SliceSong, Slices};

/// How long a song gets to decode before the run is abandoned.
pub const DECODE_TIMEOUT_MS: f64 = 20_000.0;
/// The analyser's version: a stored chart below it is made again.
pub const BEATMAP_VERSION: f64 = 4.0;

pub fn is_stale_analysis(map: Option<&BeatMap>) -> bool {
    map.and_then(|map| map.analysis_version).is_none_or(|version| version < BEATMAP_VERSION)
}

/// A chart the player picked, ready to be played.
#[derive(Clone, Debug, PartialEq)]
pub struct PickedChart {
    pub id: String,
    pub name: String,
    pub status: String,
    pub slices: Vec<Slice>,
}

impl PickedChart {
    pub fn playing(&self) -> PlayingChart {
        PlayingChart {
            id: self.id.clone(),
            name: self.name.clone(),
            status: self.status.clone(),
            note_count: self.slices.len() as u32,
        }
    }
}

/// `GET /api/slice-it/charts/$id`.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ChartAnswer {
    pub id: String,
    pub song_id: String,
    pub name: String,
    pub status: String,
    pub notes: Option<Vec<Slice>>,
}

/// The picked chart, or None for another song's or an empty one, when the generated one is played. A note keeps only
/// what a stored chart has (`toSlice`).
pub fn picked_chart(chart: ChartAnswer, song_id: &str) -> Option<PickedChart> {
    let notes = chart.notes.filter(|notes| chart.song_id == song_id && !notes.is_empty())?;
    let slices = notes
        .into_iter()
        .map(|note| Slice {
            id: note.id,
            time: note.time,
            kind: note.kind,
            lane: note.lane,
            duration: note.duration,
            speed_multiplier: note.speed_multiplier,
            ..Slice::default()
        })
        .collect();
    Some(PickedChart { id: chart.id, name: chart.name, status: chart.status, slices })
}

/// The chart this run plays, under the song's own id and track. None when the song has none that is current: the
/// TypeScript then analyses the audio and posts the chart back.
pub fn map_for_run(song: &SliceSong, picked: Option<&PickedChart>) -> Option<BeatMap> {
    let mut map = match picked {
        Some(picked) => BeatMap {
            id: song.id.clone(),
            name: song.title.clone(),
            artist: song.artist.clone(),
            bpm: if song.bpm > 0.0 { song.bpm } else { 120.0 },
            slices: Slices::Flat(picked.slices.clone()),
            ..BeatMap::default()
        },
        None => song.analysis_data.clone().filter(|map| !is_stale_analysis(Some(map)))?,
    };
    // A stored chart's own id may be older than the row, and the modifiers are seeded from it.
    map.id.clone_from(&song.id);
    map.audio_url.clone_from(&song.audio_url);
    Some(map)
}

/// A finished run as `/api/slice-it/score` takes it. Written as JSON it is the request's body.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunSummary {
    pub song_id: String,
    pub score: f64,
    pub max_combo: u32,
    pub accuracy: f64,
    pub modifiers: Modifiers,
    pub multiplayer: bool,
    /// A guide sound was on. Never sent: the server cannot check audio.
    #[serde(skip)]
    pub practice_aids: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run_token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes_resolved: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timing: Option<TimingSummary>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub song_title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration_sec: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chart_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cleared: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub missed_note_ms: Option<Vec<i64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note_count: Option<u32>,
    /// Never sent: what a new best uploads (`getReplay`). A run on a picked chart has none.
    #[serde(skip)]
    pub replay: Option<Replay>,
}

/// `useRunSummary`: None until the run has ended, and for what is never submitted (practice, autoplay, a replay, the
/// author's playtest of a draft).
pub fn run_summary(
    run: &RunState,
    settings: &Settings,
    multiplayer: bool,
    engine: Option<&GameEngine>,
) -> Option<RunSummary> {
    if run.status != GameStatus::Finished || run.song_id.is_empty() {
        return None;
    }
    let chart = run.playing_chart.as_ref();
    if chart.is_some_and(|chart| chart.status == "draft") || engine.is_some_and(GameEngine::is_unrankable) {
        return None;
    }
    let slices = engine.map_or(&[][..], GameEngine::slices);
    Some(RunSummary {
        song_id: run.song_id.clone(),
        score: run.score,
        max_combo: run.max_combo,
        accuracy: run.accuracy,
        modifiers: settings.modifiers,
        multiplayer,
        practice_aids: settings.metronome || settings.assist_tick,
        run_token: run.run_token.clone().filter(|token| !token.is_empty()),
        notes_resolved: engine.map(|e| e.run_stats().notes_resolved),
        timing: engine.and_then(GameEngine::timing_summary),
        song_title: engine.and_then(GameEngine::active_map).map(|map| map.name.clone()),
        duration_sec: slices.last().map(|slice| slice.time.ceil()),
        chart_id: chart.map(|c| c.id.clone()),
        cleared: chart.map(|_| engine.is_none_or(|e| !e.run_stats().failed)),
        missed_note_ms: chart.map(|_| missed_times_ms(slices)),
        note_count: chart.map(|c| c.note_count),
        replay: engine.filter(|_| chart.is_none()).and_then(|e| e.replay(settings)),
    })
}

kit::names!(SubmitStatus { Idle = "idle", Submitting = "submitting", Ok = "ok", Unranked = "unranked", Failed = "failed" });

#[derive(Clone, Debug, PartialEq)]
pub struct SubmitResult {
    pub status: SubmitStatus,
    pub is_new_best: bool,
    pub previous_best: Option<f64>,
    /// The stored replay's id, once uploaded.
    pub replay_id: Option<String>,
}

impl Default for SubmitResult {
    fn default() -> Self {
        Self::of(SubmitStatus::Idle)
    }
}

impl SubmitResult {
    pub fn of(status: SubmitStatus) -> Self {
        Self { status, is_new_best: false, previous_best: None, replay_id: None }
    }
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct ScoreAnswer {
    ranked: Option<bool>,
    stored: Option<bool>,
    is_new_best: Option<bool>,
    previous_best: Option<f64>,
}

/// Submits each finished run once.
#[derive(Clone, Debug, Default)]
pub struct Submitter {
    key: Option<(String, f64, bool)>,
    pub result: SubmitResult,
    replay: Option<Replay>,
}

impl Submitter {
    /// Call with the run's summary; true when it is to be posted now, as `self.result` then says.
    pub fn consider(&mut self, run: &RunSummary) -> bool {
        if run.song_id.is_empty() || run.score <= 0.0 {
            return false;
        }
        let key = Some((run.song_id.clone(), run.score, run.multiplayer));
        let is_new = self.key != key;
        if unranked_reason(&run.modifiers, run.practice_aids).is_some() {
            self.key = key;
            self.result = SubmitResult::of(SubmitStatus::Unranked);
            return false;
        }
        if !is_new {
            return false;
        }
        self.key = key;
        self.result = SubmitResult::of(SubmitStatus::Submitting);
        self.replay.clone_from(&run.replay);
        true
    }

    /// The answer to the post (`status` 0 when nobody answered). Gives the replay to upload, as `{ "replay": … }`, to
    /// `/api/slice-it/replay`: only a stored new best has one.
    pub fn answered(&mut self, status: u16, text: &str) -> Option<Replay> {
        let answer: ScoreAnswer = json::read(text).unwrap_or_default();
        if !(200..300).contains(&status) {
            let unranked = status != 0 && answer.ranked == Some(false);
            self.result = SubmitResult::of(if unranked { SubmitStatus::Unranked } else { SubmitStatus::Failed });
            return None;
        }
        let is_new_best = answer.is_new_best == Some(true);
        self.result =
            SubmitResult { is_new_best, previous_best: answer.previous_best, ..SubmitResult::of(SubmitStatus::Ok) };
        self.replay.take().filter(|_| is_new_best && answer.stored != Some(false))
    }

    /// The replay upload's answer (`{ "id": … }`); a failure is silent.
    pub fn replay_uploaded(&mut self, id: Option<String>) {
        if self.result.status == SubmitStatus::Ok {
            self.result.replay_id = id;
        }
    }
}
