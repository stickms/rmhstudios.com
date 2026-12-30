//! `/rmhmusic/songs/$songId`: `SongLoader.tsx` and `SongScreen.tsx`. The written music, the play-along (the run is
//! `engine::songs::machine`, this carries out its effects) and spot practice, whose runs are never saved.

use kit::{Answer, Cx, Html, Key, act, html};
use serde::{Deserialize, Serialize};

use super::sheet::{self, Playback};
use super::{TEXT_BUTTON, composer_name, score_view, title_pending, web};
use crate::device::{Command, Event, InstrumentId, Sequence, SoundStatus, Source};
use crate::engine::learn::activity_clock::ActivityClock;
use crate::engine::learn::schemas::{Instrument, VoiceRange};
use crate::engine::score::melody::score_to_song;
use crate::engine::scoring::timing::effective_latency_ms;
use crate::engine::songs::hear_gate::{Hearing, input_blocked_until, takes_note};
use crate::engine::songs::layout::{UNIT_PX, score_layout};
use crate::engine::songs::library::{Bests, SongBest, SongFull, Visibility};
use crate::engine::songs::machine::{self, After, Effect, Phase, SaveOutcome, State, StopReason};
use crate::engine::songs::score::{Song, Version, notes_of, phrase_at, song_beats, spelled_name};
use crate::engine::songs::scoring::{Mode, Record};
use crate::engine::songs::spot::{
    Pass, START_TEMPO_PCT, Segment, Spot, SpotAction, auto_loops, segment_song, spot_bpm, spot_reducer, spot_segments,
};
use crate::engine::songs::transpose::{song_for_range, version_for};
use crate::engine::sprint::social::{Payload, SongMode};
use crate::ui::learner::{self, Input, Load, Profile};
use crate::ui::shell::{Icon, PRIMARY, Page, SECONDARY, icon, page, t, tabs};
use crate::ui::social::{report, share};
use crate::ui::{Msg as App, Screen, Shared, input};

const BESTS: &str = "/api/rmhmusic/songs";
const SAVE: &str = "/api/rmhmusic/songs/best";
/// "Skip this note" after this long on one note.
const SKIP_AFTER_MS: f64 = 6000.0;
/// Slower plays at this share of the tempo.
const SLOW_TEMPO: f64 = 2.0 / 3.0;
const SPOT_LOOP_PAUSE_MS: f64 = 2000.0;
/// The ids of this screen's sounds and clicks.
const METRONOME: u32 = 0x7100_0000;
const PHRASE: u32 = 0x7180_0000;

/// Where the score's width in units and the written music's in pixels are measured.
const SCORE: &str = ".rmm-score";
const WRITTEN: &str = "[data-written]";

#[derive(Debug, Serialize, Deserialize)]
pub enum Msg {
    #[serde(skip)]
    Song(Answer),
    #[serde(skip)]
    Bests(Answer),
    /// The widths are read again.
    Measure,
    Scroll,
    Mode(Mode),
    Slower,
    Start,
    Stop,
    Hear,
    Skip,
    Retry,
    SpotOpen,
    SpotNext,
    SpotLoop,
    SpotExit,
    Listen(sheet::Msg),
    Share(share::Msg),
    ReportOpen,
    ReportClose,
    Report(report::Msg),
    // Waits, each with what it was asked for: a stale one is dropped.
    Tick(u32, f64),
    SkipDue(u32, usize),
    HearEnd(u32),
    HoldOver(u32),
    Loop(u32, u32),
    #[serde(skip)]
    Saved(u32, u32, Answer),
}

fn msg(m: Msg) -> App {
    App::Song(m)
}

struct Found {
    song: SongFull,
    /// None for a score with no notes.
    written: Option<Song>,
}

/// One run's screen: `SongRun`, made anew when what it plays changes.
struct Run {
    key: (Option<usize>, Version, Mode),
    machine: State,
    song: Song,
    /// Tells this run's waits and answers from an earlier one's.
    epoch: u32,
    /// The metronome under way, and the count-in's beats and the beat's length it was asked for.
    clicks: Option<(u32, f64, f64, bool)>,
    /// The phrase that sounds.
    hearing: Option<u32>,
    heard: Option<Hearing>,
    start_held: bool,
    no_sound: bool,
    waiting_on: Option<usize>,
    skip_for: Option<usize>,
    due: Option<f64>,
    cursor: i32,
    settled: bool,
    reported: u32,
    looping: bool,
}

#[derive(Default)]
pub struct Play {
    id: String,
    /// None while loading; Some(None) when there is no such song.
    found: Option<Option<Box<Found>>>,
    bests: Option<Vec<SongBest>>,
    mode: Mode,
    slow: bool,
    spot: Option<Spot>,
    run: Option<Run>,
    listen: Option<Playback>,
    share: Option<share::Share>,
    report: Option<report::Report>,
    reported: Option<report::Done>,
    clock: ActivityClock,
    /// The song the singer's range was last applied to.
    version: Version,
    /// The score window's width in units, the written music's in pixels.
    score_width: f64,
    written_width: f64,
    session: Option<InstrumentId>,
    echo: Option<bool>,
    reattack: bool,
    ids: u32,
}

impl Play {
    pub fn new(id: &str) -> Self {
        Self { id: id.to_owned(), ..Self::default() }
    }

    fn id_of(&mut self, base: u32) -> u32 {
        self.ids += 1;
        base + (self.ids & 0x7f_ffff)
    }

    fn found(&self) -> Option<&Found> {
        self.found.as_ref()?.as_deref()
    }

    /// The song as this learner reads it.
    fn song(&self, profile: Option<&Profile>) -> Option<(Song, Option<String>)> {
        let written = self.found()?.written.as_ref()?;
        match singer_range(profile) {
            Some(range) => {
                let (song, _) = song_for_range(written, range);
                let moved = (song.key != written.key).then(|| song.key.name().replace('b', "♭"));
                Some((song, moved))
            }
            None => Some((written.clone(), None)),
        }
    }

    /// Makes the run that the state of the screen calls for, or lets go of it.
    fn keep_run(&mut self, s: &Shared, cx: &mut Cx<App>) {
        let profile = s.learner.profile().filter(|_| s.learner.state() == Load::Ready);
        let wanted = profile.as_ref().and_then(|p| {
            let (song, _) = self.song(Some(p))?;
            let version = version_of(p);
            Some(match self.spot.as_ref().and_then(|spot| Some((spot, *spot.segments.get(spot.index)?))) {
                Some((spot, seg)) => {
                    ((Some(spot.index), version, spot.mode), segment_song(&song, seg.from, seg.to), version)
                }
                None => ((None, version, self.mode), song, version),
            })
        });
        if let Some((key, _, version)) = &wanted {
            self.version = *version;
            if self.run.as_ref().is_some_and(|r| r.key == *key) {
                return;
            }
        }
        self.leave_run(cx);
        self.run = wanted.map(|(key, song, version)| {
            self.ids += 1;
            Run {
                key,
                machine: State::new(&song, version, key.2),
                song,
                epoch: self.ids,
                clicks: None,
                hearing: None,
                heard: None,
                start_held: false,
                no_sound: false,
                waiting_on: None,
                skip_for: None,
                due: None,
                cursor: -1,
                settled: false,
                reported: 0,
                looping: false,
            }
        });
    }

    /// The metronome and "Hear it" stop.
    fn leave_run(&mut self, cx: &mut Cx<App>) {
        let Some(mut run) = self.run.take() else { return };
        if let Some((id, ..)) = run.clicks.take() {
            Command::Cancel(id).send(cx);
        }
        if let Some(id) = run.hearing.take() {
            Command::Cancel(id).send(cx);
        }
    }

    fn step(&mut self, event: machine::Event, s: &Shared, cx: &mut Cx<App>) {
        let Some(run) = &mut self.run else { return };
        let effects = run.machine.step(event);
        for effect in effects {
            match effect {
                Effect::Halt => {
                    if let Some((id, ..)) = self.run.as_mut().and_then(|r| r.clicks.take()) {
                        Command::Cancel(id).send(cx);
                    }
                }
                Effect::Prepare { token } => self.prepare(token, cx),
                Effect::Save { attempt, run, .. } => self.save(attempt, run, s, cx),
            }
        }
    }

    fn tempo(&self) -> Option<(f64, f64)> {
        let run = self.run.as_ref()?;
        let spot = self.spot.as_ref().filter(|_| run.key.0.is_some());
        let bpm = match spot.and_then(|s| s.tempo_pct) {
            Some(pct) => spot_bpm(&run.song, pct),
            None => (run.song.bpm * if self.slow && spot.is_none() { SLOW_TEMPO } else { 1.0 } + 0.5).floor(),
        };
        Some((bpm, 60_000.0 / bpm))
    }

    /// Play along: wake sound and start the count-in; the first click fixes the beat grid.
    fn prepare(&mut self, _token: u32, cx: &mut Cx<App>) {
        let Some((bpm, ms)) = self.tempo() else { return };
        let id = self.id_of(METRONOME);
        let Some(run) = &mut self.run else { return };
        let song = &run.song;
        let count_in = song.beats_per_bar + if song.pickup > 0.0 { song.beats_per_bar - song.pickup } else { 0.0 };
        let count = count_in + song_beats(song).ceil();
        run.clicks = Some((id, count_in, ms, false));
        Command::Wake.send(cx);
        Command::Metronome {
            id,
            bpm,
            beats_per_bar: song.beats_per_bar.max(1.0) as u32,
            count: Some(count.ceil() as u32),
        }
        .send(cx);
    }

    fn save(&mut self, attempt: u32, record: Record, _s: &Shared, cx: &mut Cx<App>) {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Body<'a> {
            song_id: &'a str,
            run: Record,
            #[serde(skip_serializing_if = "Option::is_none")]
            duration_ms: Option<f64>,
        }
        let Some(run) = &self.run else { return };
        let epoch = run.epoch;
        // A spot run keeps nothing.
        if run.key.0.is_some() {
            cx.later(0.0, msg(Msg::Saved(epoch, attempt, Answer { status: 0, text: String::new() })));
            return;
        }
        let body = Body { song_id: &self.id, run: record, duration_ms: self.clock.activity_duration_ms(cx.now) };
        cx.send("POST", SAVE, Some(&body), move |answer| msg(Msg::Saved(epoch, attempt, answer)));
    }

    fn saved(&mut self, epoch: u32, attempt: u32, answer: Answer, s: &Shared, cx: &mut Cx<App>) {
        #[derive(Deserialize)]
        struct Said {
            best: SongBest,
        }
        let spot = self.run.as_ref().is_some_and(|r| r.key.0.is_some());
        let status = answer.status;
        let outcome = if spot {
            SaveOutcome::Unsaved
        } else if let Some(said) = answer.found::<Said>() {
            // Kept even when the screen has moved on: the best is the server's now.
            self.clock.end_activity();
            let best = said.best;
            if let Some(bests) = &mut self.bests {
                bests.retain(|b| !(b.song_id == best.song_id && b.mode == best.mode));
                bests.push(best);
            } else {
                self.bests = Some(vec![best]);
            }
            SaveOutcome::Saved
        } else if status == 401 {
            SaveOutcome::Unauthorized
        } else if status == 400 {
            SaveOutcome::Invalid
        } else {
            SaveOutcome::Failed
        };
        if self.run.as_ref().is_some_and(|r| r.epoch == epoch) {
            self.step(machine::Event::Answered { attempt, outcome }, s, cx);
        }
    }

    /// The phrase has stopped: Start waits out the microphone's echo.
    fn end_hearing(&mut self, cancelled: bool, s: &Shared, cx: &mut Cx<App>) {
        let Some(run) = &mut self.run else { return };
        let Some(id) = run.hearing.take() else { return };
        if cancelled {
            Command::Cancel(id).send(cx);
            if let Some(heard) = &mut run.heard {
                heard.cancelled_at = Some(cx.now);
            }
        }
        let mic = s.learner.profile().is_some_and(|p| p.input == Input::Mic);
        let wait = input_blocked_until(run.heard.as_ref(), if mic { Source::Mic } else { Source::Keys }) - cx.now;
        run.start_held = wait > 0.0;
        if run.start_held {
            cx.later(wait, msg(Msg::HoldOver(id)));
        }
    }

    fn hear(&mut self, s: &Shared, cx: &mut Cx<App>) {
        if self.run.as_ref().is_some_and(|r| r.hearing.is_some()) {
            return self.end_hearing(true, s, cx);
        }
        let sound = s.learner.profile().map(|p| p.sound());
        let Some((_, ms)) = self.tempo() else { return };
        let id = self.id_of(PHRASE);
        let Some(run) = &mut self.run else { return };
        run.no_sound = false;
        let (from, to) = phrase_at(&run.song, run.machine.cursor().max(0));
        let notes = notes_of(&run.song);
        let Some(phrase) = notes.get(from..to).filter(|p| !p.is_empty()) else { return };
        let total: f64 = phrase.iter().map(|n| n.beats * ms).sum();
        Command::Wake.send(cx);
        Command::Play(Sequence {
            id,
            notes: phrase.iter().map(|n| run.key.1.sounding(n.written)).collect(),
            gaps_ms: phrase[..phrase.len() - 1].iter().map(|n| n.beats * ms).collect(),
            holds_ms: phrase.iter().map(|n| n.beats * ms * 0.92).collect(),
            velocity: None,
            instrument: sound,
        })
        .send(cx);
        run.hearing = Some(id);
        run.heard = Some(Hearing { started_at: cx.now, ends_at: cx.now + total, cancelled_at: None });
        cx.later(total, msg(Msg::HearEnd(id)));
    }

    fn start(&mut self, s: &Shared, cx: &mut Cx<App>) {
        let Some(run) = &self.run else { return };
        if run.hearing.is_some() || run.start_held || matches!(run.machine.phase, Phase::Saving { .. }) {
            return;
        }
        let spot = run.key.0.is_some();
        if !matches!(run.machine.phase, Phase::Ready { .. }) {
            self.step(machine::Event::Again, s, cx);
        }
        // The run's length, for the practice log, counts from Start. A spot run is not logged.
        if !spot {
            self.clock.begin_activity(cx.now);
        }
        Command::Wake.send(cx);
        self.step(machine::Event::Start { at: cx.now }, s, cx);
    }

    fn open_spot(&mut self) {
        let Some(run) = &self.run else { return };
        let Some(record) = run.machine.record() else { return };
        let segments = spot_segments(&run.song, record);
        self.spot = spot_reducer(None, SpotAction::Open(segments, run.key.2));
    }

    /// After anything: what follows from how the run now stands.
    fn follow(&mut self, s: &Shared, cx: &mut Cx<App>) {
        self.keep_run(s, cx);
        // A dialog over a play-along run drops it.
        if s.setup.open && self.live() {
            self.step(machine::Event::Stop(StopReason::Dialog), s, cx);
        }
        let Some(run) = &mut self.run else { return };
        // One tick at the next due time.
        let due = run.machine.next_due();
        if run.due != due {
            run.due = due;
            if let Some(due) = due {
                cx.later((due - cx.now).max(0.0), msg(Msg::Tick(run.epoch, due)));
            }
        }
        let waiting = match run.machine.phase {
            Phase::Waiting { index, .. } => Some(index),
            _ => None,
        };
        if run.waiting_on != waiting {
            run.waiting_on = waiting;
            if let Some(index) = waiting {
                cx.later(SKIP_AFTER_MS, msg(Msg::SkipDue(run.epoch, index)));
            }
        }
        // A spot run's pass follows the tempo.
        if run.key.0.is_some()
            && run.reported != run.machine.runs
            && let Some(record) = run.machine.record()
        {
            run.reported = run.machine.runs;
            self.spot = spot_reducer(self.spot.take(), SpotAction::Pass(record.clone()));
        }
        let settled = run.machine.record().is_some() && !matches!(run.machine.phase, Phase::Saving { .. });
        if settled && !run.settled {
            cx.focus("[data-again]");
        }
        run.settled = settled;
        // While looping, the next pass starts after a pause to read the result in.
        let looping = run.key.0.is_some()
            && self.spot.as_ref().is_some_and(auto_loops)
            && settled
            && !s.setup.open
            && run.hearing.is_none()
            && !run.start_held;
        if looping && !run.looping {
            cx.later(SPOT_LOOP_PAUSE_MS, msg(Msg::Loop(run.epoch, run.machine.runs)));
        }
        run.looping = looping;
        let cursor = run.machine.cursor();
        if run.cursor != cursor {
            run.cursor = cursor;
            cx.later(0.0, msg(Msg::Scroll));
        }
    }

    fn live(&self) -> bool {
        self.run.as_ref().is_some_and(|r| matches!(r.machine.phase, Phase::Counting { .. } | Phase::Playing { .. }))
    }

    fn in_run(&self) -> bool {
        self.live() || self.run.as_ref().is_some_and(|r| matches!(r.machine.phase, Phase::Waiting { .. }))
    }

    fn measure(&mut self, cx: &mut Cx<App>) {
        let score = web_width(SCORE).map_or(self.score_width, |w| (w / UNIT_PX).floor());
        let written = web_width(WRITTEN).unwrap_or(self.written_width);
        if score != self.score_width || written != self.written_width {
            (self.score_width, self.written_width) = (score, written);
            cx.later(0.0, msg(Msg::Scroll));
        }
    }

    /// Keeps the cursor's system at the top of the window.
    fn scroll(&self) {
        let Some(run) = &self.run else { return };
        if self.score_width <= 0.0 {
            return;
        }
        let layout = score_layout(&run.song, run.key.1, self.score_width);
        let cursor = run.machine.cursor();
        let system = usize::try_from(cursor).ok().and_then(|c| layout.system_of.get(c).copied()).unwrap_or(0);
        let top = layout.systems.get(system).map_or(0.0, |s| s.top) * UNIT_PX;
        web::scroll_box(SCORE, top, cursor > 0);
    }
}

fn web_width(selector: &str) -> Option<f64> {
    crate::ui::env::width(selector).filter(|w| *w > 0.0)
}

fn singer_range(profile: Option<&Profile>) -> Option<VoiceRange> {
    profile
        .filter(|p| p.instrument == learner::Instrument::Voice)
        .map(|p| crate::engine::voice::resolve_voice_range(p.voice_range.as_ref().and_then(|v| v.as_deref())))
}

fn version_of(p: &Profile) -> Version {
    let instrument = match p.instrument {
        learner::Instrument::Piano => Instrument::Piano,
        learner::Instrument::Guitar => Instrument::Guitar,
        learner::Instrument::Voice => Instrument::Voice,
    };
    version_for(instrument, singer_range(Some(p)))
}

fn pitch_name(midi: i32) -> &'static str {
    ["C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B"][midi.rem_euclid(12) as usize]
}

// ── The words of spot practice (`spot-text.ts`) ──

fn segment_name(seg: &Segment) -> String {
    let t = t();
    let (from, to) = (seg.from_number, seg.to_number);
    if from == to {
        if from == 0 {
            t.s("spot-pickup", "Pickup").to_owned()
        } else {
            t.with("spot-bar", "Bar {{n}}", &[("n", &from)]).into_owned()
        }
    } else if from == 0 {
        t.with("spot-pickup-bars", "Pickup to bar {{to}}", &[("to", &to)]).into_owned()
    } else {
        t.with("spot-bars", "Bars {{from}}–{{to}}", &[("from", &from), ("to", &to)]).into_owned()
    }
}

fn spot_intro(mode: Mode, bars: &str) -> String {
    let t = t();
    if mode == Mode::Play {
        let pct = START_TEMPO_PCT;
        t.with(
            "spot-intro-play",
            "{{bars}}, on a loop. It starts at {{pct}}% of the tempo and speeds up after each clean pass.",
            &[("bars", &bars), ("pct", &pct)],
        )
        .into_owned()
    } else {
        t.with("spot-intro-wait", "{{bars}}, on a loop. Play each note when you are ready.", &[("bars", &bars)])
            .into_owned()
    }
}

fn spot_tempo_line(spot: &Spot) -> String {
    let t = t();
    let n = spot.pass + 1;
    match spot.tempo_pct {
        None => t.with("spot-pass", "Pass {{n}}", &[("n", &n)]).into_owned(),
        Some(pct) => t.with("spot-tempo", "Tempo {{pct}}% · Pass {{n}}", &[("pct", &pct), ("n", &n)]).into_owned(),
    }
}

fn spot_result_line(last: &Pass) -> String {
    let t = t();
    let (Some(was), Some(next)) = (last.tempo_pct, last.next_tempo_pct) else {
        return if last.clean {
            t.s("spot-clean-wait", "Clean pass. These bars are solid.").to_owned()
        } else {
            t.s("spot-retry-wait", "Not clean yet. Try these bars again.").to_owned()
        };
    };
    if last.mastered {
        return t.s("spot-mastered", "Clean at full tempo. These bars are solid.").to_owned();
    }
    let pct: &[(&str, &dyn std::fmt::Display)] = &[("pct", &next)];
    if last.clean {
        t.with("spot-clean-up", "Clean pass. Tempo is now {{pct}}%.", pct).into_owned()
    } else if next < was {
        t.with("spot-slow-down", "Several notes were off. Tempo is back to {{pct}}%.", pct).into_owned()
    } else if last.problems >= 3 {
        t.with("spot-slow-floor", "Several notes were off. Staying at {{pct}}%.", pct).into_owned()
    } else {
        t.with("spot-almost", "Almost: {{n}} to fix. Same tempo again.", &[("n", &last.problems)]).into_owned()
    }
}

// ── The run's lines ──

struct At {
    current: String,
    index: i32,
    total: usize,
    bar: usize,
    bars: usize,
    wrong_name: &'static str,
    octave_off: bool,
    guitar_written: bool,
}

/// The sheet's line and what the live region says.
fn describe(state: &State, at: &At) -> (String, String) {
    let t = t();
    let both = |line: &str| (line.to_owned(), line.to_owned());
    match &state.phase {
        Phase::Ready { stopped: Some(why) } => both(match why {
            StopReason::Sound => t.s("song-stopped-sound", "Sound stopped, so this run was dropped. Start again."),
            StopReason::Dialog => {
                t.s("song-stopped-dialog", "The run stopped while the settings were open. Start again.")
            }
            StopReason::Away => t.s("song-stopped-away", "You left the page, so this run was dropped. Start again."),
        }),
        Phase::Ready { stopped: None } => {
            let line = if state.mode == Mode::Wait {
                t.s("song-intro-wait", "Play each note when you are ready. The cursor waits for you.")
            } else {
                t.s("song-intro-play", "One bar of clicks counts you in. Then play along in time.")
            };
            (line.to_owned(), String::new())
        }
        Phase::Waiting { .. } => {
            let note = &at.current;
            let vars: &[(&str, &dyn std::fmt::Display)] = &[("note", note), ("played", &at.wrong_name)];
            let line = if at.guitar_written {
                t.with(
                    "song-wait-guitar-octave",
                    "Guitar sounds an octave below the staff: play the {{note}} one octave lower.",
                    vars,
                )
            } else if at.octave_off {
                t.with("song-wait-octave", "That {{note}} is in another octave. Play the one written.", vars)
            } else if !at.wrong_name.is_empty() {
                t.with("song-wait-wrong", "That was {{played}}. Play {{note}}.", vars)
            } else {
                t.with("song-wait-play", "Play {{note}}.", vars)
            }
            .into_owned();
            // Each note is said with its number, so a repeated name is said again.
            let n = at.index + 1;
            let said = if !at.wrong_name.is_empty() {
                line.clone()
            } else if at.bar == 0 {
                t.with(
                    "song-wait-said-pickup",
                    "Note {{n}} of {{total}}, pickup: {{note}}",
                    &[("n", &n), ("total", &at.total), ("note", note)],
                )
                .into_owned()
            } else {
                t.with(
                    "song-wait-said-note",
                    "Note {{n}} of {{total}}, bar {{bar}}: {{note}}",
                    &[("n", &n), ("total", &at.total), ("bar", &at.bar), ("note", note)],
                )
                .into_owned()
            };
            (line, said)
        }
        Phase::Counting { .. } => both(t.s("rhythm-tap-listen", "Listen to the count.")),
        Phase::Playing { cursor, .. } => {
            if *cursor < 0 {
                both(t.s("rhythm-tap-listen", "Listen to the count."))
            } else if at.bar == 0 {
                both(t.s("song-play-pickup", "Pickup"))
            } else {
                both(&t.with("song-play-bar", "Bar {{bar}} of {{bars}}", &[("bar", &at.bar), ("bars", &at.bars)]))
            }
        }
        _ => {
            let Some(s) = state.summary() else { return (String::new(), String::new()) };
            if state.mode == Mode::Wait {
                let text = t.count(
                    "song-result-wait",
                    "Right first time: {{right}} of {{total}} note.",
                    "Right first time: {{right}} of {{total}} notes.",
                    s.total as i64,
                );
                both(&text.replace("{{right}}", &s.right.to_string()).replace("{{total}}", &s.total.to_string()))
            } else {
                both(&t.with(
                    "song-result-play",
                    "Notes right: {{right}} of {{total}}. Early: {{early}}. Late: {{late}}.",
                    &[("right", &s.right), ("total", &s.total), ("early", &s.early), ("late", &s.late)],
                ))
            }
        }
    }
}

/// `best`: None while loading, Some(None) when there is none.
fn save_line(state: &State, best: Option<Option<u32>>) -> String {
    let t = t();
    let score = state.summary().map_or(0.0, |s| s.score);
    let score = kit::js::short(score).to_string();
    match &state.phase {
        Phase::Saving { .. } => t.s("lesson-saving", "Saving…").to_owned(),
        Phase::Done { after: After::Saved, .. } => match best.flatten() {
            None => t.with("song-saved", "Saved. Score {{score}}.", &[("score", &score)]).into_owned(),
            Some(best) => t
                .with(
                    "song-saved-best",
                    "Saved. Score {{score}}, your best {{best}}.",
                    &[("score", &score), ("best", &best)],
                )
                .into_owned(),
        },
        Phase::Failed { .. } => t.s("song-save-failed", "Couldn't save this run.").to_owned(),
        Phase::Done { after: After::SignedOut, .. } => {
            t.s("sprint-signed-out", "Not saved: sign in again to keep your results.").to_owned()
        }
        Phase::Done { after: After::Unsaved, .. } => {
            t.with("song-unsaved", "Score {{score}}. Not saved.", &[("score", &score)]).into_owned()
        }
        _ => match best {
            None => String::new(),
            Some(None) => t.s("song-best-none", "No best yet.").to_owned(),
            Some(Some(best)) => t.with("song-best", "Your best: {{score}}", &[("score", &best)]).into_owned(),
        },
    }
}

fn notehead(filled: bool) -> Html {
    html! {
        svg viewBox="0 0 16 12" aria-hidden="true" focusable="false" class="shrink-0 overflow-visible h-5 w-7 text-app-accent" {
            ellipse cx="8" cy="6" rx="6.5" ry="4.4" transform="rotate(-20 8 6)" fill=(if filled { "currentColor" } else { "none" })
                stroke="currentColor" stroke-width="1.6" {}
        }
    }
}

fn frame(score: Html, line: &str, sub: Html, sub_key: &str, controls: Html, answers: Html, said: &str) -> Html {
    html! {
        div class="space-y-4" data-key="run" {
            section class="rmm-sheet space-y-2 p-3 sm:p-5" {
                (score)
                p data-key={ "line:" (line) } class="min-h-12 text-center text-sm leading-6 text-app-text" { (line) }
                div data-key={ "sub:" (sub_key) }
                    class="flex min-h-12 items-center justify-center text-center text-sm leading-6 text-app-text-muted" { (sub) }
                div class="flex h-11 items-center justify-center gap-3" data-key="controls" { (controls) }
                p role="status" data-key="said" class="sr-only" { (said) }
            }
            div class="rmm-input-region" data-key="answers" { (answers) }
        }
    }
}

/// The run before the song or the settings are there.
fn skeleton() -> Html {
    let t = t();
    let score = html! {
        div aria-hidden="true" class="rmm-score" { div class="app-skeleton h-full w-full" {} }
    };
    let controls = html! {
        button type="button" disabled class={ (PRIMARY) " min-w-24" } { (t.s("sprint-start", "Start")) }
        button type="button" disabled class=(SECONDARY) { (t.s("song-hear", "Hear it")) }
        button type="button" disabled class=(TEXT_BUTTON) { (t.s("song-slower", "Slower")) }
    };
    frame(score, "", html! {}, "", controls, html! { div aria-hidden="true" class="app-skeleton h-full w-full" {} }, "")
}

impl Play {
    fn mode_tabs(&self, locked: bool) -> Html {
        let t = t();
        let chosen = self.mode.name();
        let html = tabs(
            t.s("song-modes", "How to play"),
            "rmm-song",
            chosen,
            &[
                ("wait", t.s("song-mode-wait", "Wait for me"), msg(Msg::Mode(Mode::Wait))),
                ("play", t.s("song-mode-play", "Play along"), msg(Msg::Mode(Mode::Play))),
            ],
        );
        if !locked {
            return html;
        }
        kit::Html::from_already_escaped(html.into_string().replace("role=\"tab\"", "disabled role=\"tab\""))
    }

    fn run_view(&self, s: &Shared, run: &Run, profile: &Profile) -> Html {
        let t = t();
        let state = &run.machine;
        let spot = self.spot.as_ref().filter(|_| run.key.0.is_some());
        let seg = spot.and_then(|sp| sp.segments.get(sp.index));
        let notes = notes_of(&run.song);
        let live = self.live();
        let finished = state.record().is_some();
        let cursor = state.cursor();
        let marks = state.marks();
        let best = self
            .bests
            .as_ref()
            .filter(|_| spot.is_none())
            .map(|bests| bests.iter().find(|b| b.song_id == self.id && b.mode == state.mode).map(|b| b.best_score));
        let pickup = run.song.pickup > 0.0;
        let base = seg.map_or(usize::from(!pickup), |seg| seg.from_number);
        let bar_of = |i: usize| notes.get(i).map_or(0, |n| n.bar) + base;
        let bars = run.song.bars.len() - usize::from(pickup);
        let total_bars = match (spot, self.found().and_then(|f| f.written.as_ref())) {
            (Some(_), Some(w)) => w.bars.len() - usize::from(w.pickup > 0.0),
            _ => bars,
        };
        let (want, last_wrong) = match &state.phase {
            Phase::Waiting { index, last_wrong, .. } => (state.pitches.get(*index).copied(), *last_wrong),
            _ => (None, None),
        };
        let current = usize::try_from(cursor).ok().and_then(|c| notes.get(c));
        let (mut line, mut said) = describe(
            state,
            &At {
                current: current.map(spelled_name).unwrap_or_default(),
                index: cursor,
                total: notes.len(),
                bar: usize::try_from(cursor).map_or(0, bar_of),
                bars: total_bars,
                wrong_name: last_wrong.map_or("", pitch_name),
                octave_off: last_wrong.zip(want).is_some_and(|(a, b)| pitch_name(a) == pitch_name(b)),
                guitar_written: run.key.1 == Version::Guitar && last_wrong.zip(want).is_some_and(|(a, b)| a == b + 12),
            },
        );
        if let (Some(spot), Some(seg)) = (spot, seg) {
            if matches!(state.phase, Phase::Ready { stopped: None }) {
                line = spot_intro(spot.mode, &segment_name(seg));
                said = String::new();
            } else if finished && let Some(last) = &spot.last {
                line = spot_result_line(last);
                said = line.clone();
            }
        }
        // The microphone hears a repeated pitch only once it stops or is struck clearly again.
        let mic_repeat = profile.input == Input::Mic
            && matches!(state.phase, Phase::Waiting { index, .. } if index > 0 && state.pitches.get(index) == state.pitches.get(index - 1));
        let sub = if run.no_sound {
            t.s("song-no-sound", "Sound isn't playing.").to_owned()
        } else if mic_repeat {
            t.s("song-mic-repeat", "Stop the string or take a breath between repeated notes.").to_owned()
        } else if let Some(spot) = spot {
            spot_tempo_line(spot)
        } else {
            save_line(state, best)
        };
        let can_skip = run.waiting_on.is_some() && run.skip_for == run.waiting_on;
        let label = t.with(
            "song-score-label",
            "The score of {{title}}: {{bars}} bars, {{beats}} beats to a bar.",
            &[
                ("title", &run.song.title),
                ("bars", &bars),
                ("beats", &kit::js::short(run.song.beats_per_bar).to_string()),
            ],
        );
        let layout = (self.score_width > 0.0).then(|| score_layout(&run.song, run.key.1, self.score_width));
        let score = score_view::view(layout.as_ref(), cursor, &marks, &label);
        let in_run = self.in_run();
        let held = run.hearing.is_some() || run.start_held || matches!(state.phase, Phase::Saving { .. });
        let controls = html! {
            @if in_run {
                button type="button" data-key="stop" data-do=(act(&msg(Msg::Stop))) class={ (SECONDARY) " min-w-24" } {
                    (t.s("song-stop", "Stop"))
                }
            } @else {
                button type="button" data-key="start" data-again="" disabled[held] data-do=(act(&msg(Msg::Start)))
                    class={ (PRIMARY) " min-w-24" } {
                    @if spot.is_some() && finished { (t.s("spot-again", "Play again")) } @else { (t.s("sprint-start", "Start")) }
                }
            }
            button type="button" data-key="hear" disabled[live] data-do=(act(&msg(Msg::Hear)))
                aria-pressed=(if run.hearing.is_some() { "true" } else { "false" }) class=(SECONDARY) {
                (t.s("song-hear", "Hear it"))
            }
            @if spot.is_none() {
                button type="button" data-key="slower" disabled[live] data-do=(act(&msg(Msg::Slower)))
                    aria-pressed=(if self.slow { "true" } else { "false" }) class=(TEXT_BUTTON) {
                    (t.s("song-slower", "Slower"))
                }
            }
        };
        let sharps = notes.iter().any(|n| n.alter != 0);
        let answers = if let Some(summary) = state.summary().filter(|_| spot.is_none()) {
            let stars = i64::from(summary.stars);
            let segments = state.record().map(|r| spot_segments(&run.song, r)).unwrap_or_default();
            html! {
                div class="rmm-sheet flex h-full flex-col items-center-safe justify-center-safe gap-3 overflow-y-auto p-4 text-center" data-key="result" {
                    p class="flex justify-center gap-1" role="img"
                        aria-label=(t.count("lesson-stars", "{{count}} star", "{{count}} stars", stars)) {
                        @for i in 0..3 { (notehead(i < stars)) }
                    }
                    @match &state.phase {
                        Phase::Failed { .. } => {
                            button type="button" data-do=(act(&msg(Msg::Retry))) class=(SECONDARY) { (t.s("retry", "Try again")) }
                        }
                        Phase::Done { after: After::SignedOut, .. } => {
                            a href={ "/login?callbackURL=%2Frmhmusic%2Fsongs%2F" (super::encode(&self.id)) } class=(SECONDARY) {
                                (t.s("sign-in", "Sign in"))
                            }
                        }
                        _ => {
                            div class="flex flex-wrap items-center justify-center gap-x-5 gap-y-2" {
                                @if let Some(first) = segments.first().filter(|_| !matches!(state.phase, Phase::Saving { .. })) {
                                    div class="flex w-full flex-col items-center gap-1" data-key="weakest" {
                                        p class="text-sm leading-6 text-app-text-muted" {
                                            (t.with("spot-weakest", "Worth another go: {{bars}}.", &[("bars", &segment_name(first))]))
                                        }
                                        button type="button" data-do=(act(&msg(Msg::SpotOpen))) class=(SECONDARY) {
                                            (t.s("spot-practice", "Practice these bars"))
                                        }
                                    }
                                }
                                a href="/rmhmusic/songs" class=(TEXT_BUTTON) { (t.s("song-choose", "Choose another song")) }
                                @if let Some(share) = &self.share {
                                    (share.view(Some(t.s("share-best", "Share best")), |m| msg(Msg::Share(m))))
                                }
                            }
                        }
                    }
                }
            }
        } else {
            match profile.input {
                input @ (Input::Mic | Input::Midi) => html! {
                    div class="h-full" data-key="device" { (input::device_region(s, input)) }
                },
                Input::Keys => html! {
                    div class="rmm-sheet flex h-full flex-col items-center justify-center gap-2 p-4 text-center" data-key="computer" {
                        p class="text-sm leading-6 text-app-text-muted" {
                            (t.s("flash-keys-region", "Your computer keys are a piano: A, S, D, F, G, H, J and K play C, D, E, F, G, A, B and C."))
                        }
                        @if sharps {
                            p class="text-sm leading-6 text-app-text-muted" {
                                (t.s("song-keys-black", "For sharps: W, E, T, Y and U play C♯, D♯, F♯, G♯ and A♯."))
                            }
                        }
                    }
                },
                Input::Screen => s.keys.view(s, "-mx-2 max-[332px]:-mx-3.5 sm:mx-0"),
            }
        };
        let (sub_html, sub_key) = if can_skip {
            let button = html! {
                button type="button" data-do=(act(&msg(Msg::Skip))) class=(TEXT_BUTTON) {
                    (t.s("song-skip", "Skip this note"))
                }
            };
            (button, "control".to_owned())
        } else {
            (html! { (sub) }, sub.clone())
        };
        frame(score, &line, sub_html, &sub_key, controls, answers, &said)
    }

    fn spot_bar(&self, spot: &Spot) -> Html {
        let t = t();
        let bars = spot.segments.get(spot.index).map(segment_name).unwrap_or_default();
        let heading = t.with(
            "spot-heading",
            "Practising {{bars}} ({{n}} of {{total}})",
            &[("bars", &bars), ("n", &(spot.index + 1)), ("total", &spot.segments.len())],
        );
        html! {
            div class="flex min-h-11 flex-wrap items-center justify-between gap-x-4 gap-y-1" data-key="spot" {
                p class="text-base leading-6 text-app-text" { (heading) }
                div class="flex flex-wrap items-center gap-x-3 gap-y-1" {
                    button type="button" data-do=(act(&msg(Msg::SpotLoop))) aria-pressed=(if spot.looping { "true" } else { "false" })
                        class=(TEXT_BUTTON) {
                        @if spot.looping { (t.s("spot-loop-on", "Keep looping: on")) } @else { (t.s("spot-loop-off", "Keep looping: off")) }
                    }
                    @if spot.segments.len() > 1 {
                        button type="button" data-do=(act(&msg(Msg::SpotNext))) class=(SECONDARY) { (t.s("spot-next", "Next bars")) }
                    }
                    button type="button" data-do=(act(&msg(Msg::SpotExit))) class=(TEXT_BUTTON) {
                        (t.s("spot-whole", "Play the whole song"))
                    }
                }
            }
        }
    }

    fn player_body(&self, s: &Shared, song: &Song, moved: Option<&str>) -> Html {
        let t = t();
        let load = s.learner.state();
        if let Load::Failed { unauthorized } = load {
            return html! {
                div role="alert" class="rmm-sheet space-y-3 p-4" data-key="failed" {
                    p class="text-app-text" {
                        @if unauthorized {
                            (t.s("error-signed-out", "Your session ended. Sign in again to continue."))
                        } @else {
                            (t.s("sprint-load-failed", "Couldn't load your settings."))
                        }
                    }
                    @if unauthorized {
                        a href={ "/login?callbackURL=%2Frmhmusic%2Fsongs%2F" (super::encode(&self.id)) } class=(PRIMARY) {
                            (t.s("sign-in", "Sign in"))
                        }
                    } @else {
                        button type="button" data-do=(act(&App::Learner(learner::Msg::Retry))) class=(PRIMARY) {
                            (t.s("retry", "Try again"))
                        }
                    }
                }
            };
        }
        let running = self.in_run();
        let profile = s.learner.profile().filter(|_| load == Load::Ready);
        let run = self.run.as_ref().zip(profile.as_ref());
        let panel = match run {
            Some((run, profile)) => self.run_view(s, run, profile),
            None => skeleton(),
        };
        html! {
            div class="space-y-4" data-key="player" {
                p class="min-h-6 text-sm leading-6 text-app-text-muted" {
                    (composer_name(&song.composer))
                    @if let Some(name) = moved {
                        " · " (t.with("song-moved-key", "Moved to {{name}} major for your voice.", &[("name", &name)]))
                    }
                }
                p id="rmm-song-locked" class="sr-only" {
                    @if running { (t.s("song-locked", "Stop the run to change how you play or your input.")) }
                }
                @if let Some(spot) = self.spot.as_ref().filter(|_| run.is_some()) {
                    (self.spot_bar(spot))
                    div data-key="spot-panel" { (panel) }
                } @else {
                    (self.mode_tabs(running || load == Load::Loading))
                    div role="tabpanel" data-key="panel" id={ "rmm-song-panel-" (self.mode.name()) }
                        aria-labelledby={ "rmm-song-tab-" (self.mode.name()) } {
                        (panel)
                    }
                }
            }
        }
    }
}

impl Screen for Play {
    fn enter(&mut self, _: &mut Shared, cx: &mut Cx<App>) {
        cx.get(&["/api/rmhmusic/songbook/", &self.id].concat(), |a| msg(Msg::Song(a)));
        cx.get(BESTS, |a| msg(Msg::Bests(a)));
        // A window that changes its size is measured again.
        web::on_resize("[data-measure]");
    }

    fn update(&mut self, m: App, s: &mut Shared, cx: &mut Cx<App>) {
        let App::Song(m) = m else { return };
        match m {
            Msg::Song(answer) => {
                let found = answer.found::<SongFull>().map(|song| {
                    let written = score_to_song(&song.score, &song.id, &song.title, &song.composer);
                    self.listen = Some(Playback::new(&song.score));
                    Box::new(Found { song, written })
                });
                self.found = Some(found);
                cx.later(0.0, msg(Msg::Measure));
            }
            Msg::Bests(answer) => {
                self.bests = Some(answer.found::<Bests>().map(|b| b.bests).unwrap_or_default());
            }
            Msg::Measure => self.measure(cx),
            Msg::Scroll => self.scroll(),
            Msg::Mode(mode) => {
                if !self.in_run() {
                    self.mode = mode;
                }
            }
            Msg::Slower => self.slow = !self.slow,
            Msg::Start => self.start(s, cx),
            Msg::Stop => self.step(machine::Event::Again, s, cx),
            Msg::Hear => self.hear(s, cx),
            Msg::Skip => self.step(machine::Event::Skip, s, cx),
            Msg::Retry => self.step(machine::Event::Retry, s, cx),
            Msg::SpotOpen => self.open_spot(),
            Msg::SpotNext => self.spot = spot_reducer(self.spot.take(), SpotAction::Next),
            Msg::SpotLoop => self.spot = spot_reducer(self.spot.take(), SpotAction::ToggleLoop),
            Msg::SpotExit => self.spot = None,
            Msg::Listen(m) => {
                let sound = s.learner.profile().map(|p| p.sound());
                if let Some(listen) = &mut self.listen {
                    listen.update(m, None, sound, cx, |m| msg(Msg::Listen(m)));
                }
            }
            Msg::Share(m) => {
                if let Some(share) = &mut self.share {
                    share.update(m, cx, |m| msg(Msg::Share(m)));
                }
            }
            Msg::ReportOpen => {
                self.reported = None;
                self.report = Some(report::Report::song(self.id.clone()));
            }
            Msg::ReportClose => self.report = None,
            Msg::Report(m) => {
                if let Some(report) = &mut self.report
                    && let Some(done) = report.update(m, cx, |m| msg(Msg::Report(m)))
                {
                    self.reported = Some(done);
                    self.report = None;
                }
            }
            Msg::Tick(epoch, due) => {
                if self.run.as_ref().is_some_and(|r| r.epoch == epoch && r.due == Some(due)) {
                    let at = due.max(cx.now);
                    self.step(machine::Event::Tick { at }, s, cx);
                }
            }
            Msg::SkipDue(epoch, index) => {
                if let Some(run) = self.run.as_mut().filter(|r| r.epoch == epoch && r.waiting_on == Some(index)) {
                    run.skip_for = Some(index);
                }
            }
            Msg::HearEnd(id) => {
                if self.run.as_ref().is_some_and(|r| r.hearing == Some(id)) {
                    self.end_hearing(false, s, cx);
                }
            }
            Msg::HoldOver(_) => {
                if let Some(run) = &mut self.run {
                    run.start_held = false;
                }
            }
            Msg::Loop(epoch, runs) => {
                if self.run.as_ref().is_some_and(|r| r.epoch == epoch && r.machine.runs == runs && r.looping) {
                    self.start(s, cx);
                }
            }
            Msg::Saved(epoch, attempt, answer) => self.saved(epoch, attempt, answer, s, cx),
        }
    }

    fn settle(&mut self, s: &Shared, cx: &mut Cx<App>) {
        if !self.reattack {
            self.reattack = true;
            // A song repeats notes: a held pitch starts again when it is struck again.
            Command::Reattack(true).send(cx);
        }
        if let Some(profile) = s.learner.profile() {
            let sound = profile.sound();
            if self.session != Some(sound) {
                self.session = Some(sound);
                Command::Session(Some(sound)).send(cx);
                self.echo = None;
            }
            let echo = !s.setup.open;
            if self.echo != Some(echo) {
                self.echo = Some(echo);
                Command::Echo { on: echo, instrument: Some(sound) }.send(cx);
            }
        }
        let had = self.run.is_some();
        self.follow(s, cx);
        if !had && self.run.is_some() {
            cx.later(0.0, msg(Msg::Measure));
        }
        // The share button offers the best that is kept now.
        let best = self.bests.as_ref().and_then(|b| b.iter().find(|b| b.song_id == self.id && b.mode == self.mode));
        let mode = if self.mode == Mode::Wait { SongMode::Wait } else { SongMode::Play };
        let score = best.map(|b| b.best_score);
        if let (Some(score), Some(found)) = (score, self.found())
            && !self.share.as_ref().is_some_and(share::Share::is_open)
        {
            let version = match self.version {
                Version::Guitar => "guitar",
                Version::Piano => "piano",
                _ => "voice",
            };
            let preview = Payload::Song {
                v: 1,
                song_id: self.id.clone(),
                title: Some(found.song.title.chars().take(120).collect()),
                composer: Some(found.song.composer.chars().take(120).collect()),
                mode,
                version: version.to_owned(),
                score: f64::from(score),
                stars: crate::engine::scoring::stars::stars_for(f64::from(score)),
            };
            self.share = Some(share::Share::new(share::Target::Song { song_id: self.id.clone(), mode }, preview));
        } else if score.is_none() {
            self.share = None;
        }
    }

    fn heard(&mut self, event: &Event, s: &mut Shared, cx: &mut Cx<App>) {
        match event {
            Event::Note(note) => {
                let taken = self.run.as_ref().is_some_and(|r| takes_note(r.heard.as_ref(), note.time, note.source));
                if !s.setup.open && taken {
                    self.step(machine::Event::Note(*note), s, cx);
                }
            }
            Event::Beat { id, at, .. } => {
                let Some(run) = &mut self.run else { return };
                let Some((mine, count_in, ms, begun)) = &mut run.clicks else { return };
                if mine != id || *begun {
                    return;
                }
                *begun = true;
                let t0 = at + *count_in * *ms;
                let beat_ms = *ms;
                let Phase::Counting { token } = run.machine.phase else { return };
                let latency = s.learner.profile().map_or(0.0, |p| p.latency_ms as f64);
                let begin = machine::Event::Begin {
                    token,
                    t0,
                    beat_ms,
                    latency_ms: effective_latency_ms(latency),
                    calibrated: latency != 0.0,
                };
                self.step(begin, s, cx);
            }
            Event::Refused(id) => {
                if let Some(listen) = &mut self.listen {
                    listen.refused(*id, cx);
                }
                let Some(run) = &mut self.run else { return };
                if run.hearing == Some(*id) {
                    run.hearing = None;
                    run.heard = None;
                    run.no_sound = true;
                } else if run.clicks.is_some_and(|c| c.0 == *id) {
                    self.step(machine::Event::Stop(StopReason::Sound), s, cx);
                }
            }
            Event::Sound { status, .. } => {
                if *status != SoundStatus::Ready && self.live() {
                    self.step(machine::Event::Stop(StopReason::Sound), s, cx);
                }
            }
            Event::Away(_) => {
                if self.live() {
                    self.step(machine::Event::Stop(StopReason::Away), s, cx);
                }
            }
            _ => {}
        }
    }

    fn key(&self, key: &Key) -> Option<App> {
        if key.key != "Escape" {
            None
        } else if self.report.is_some() {
            Some(msg(Msg::ReportClose))
        } else {
            self.share.as_ref().filter(|s| s.is_open()).map(|_| msg(Msg::Share(share::Msg::Close)))
        }
    }

    fn view(&self, s: &Shared) -> Html {
        let t = t();
        let back = Some(("/rmhmusic/songs", t.s("song-back", "All songs")));
        // Pressed when the window's size changes.
        let measure = html! {
            button type="button" hidden data-measure="" data-key="measure" data-do=(act(&msg(Msg::Measure))) {}
        };
        let Some(found) = &self.found else {
            let body = html! {
                (title_pending())
                div class="space-y-4" {
                    p aria-hidden="true" class="flex min-h-6 items-center" { span class="app-skeleton h-3.5 w-40" {} }
                    (self.mode_tabs(true))
                    (skeleton())
                }
                (measure)
            };
            return page(s, Page { back, busy: true, ..Page::titled("\u{a0}") }, body);
        };
        let Some(found) = found.as_deref() else {
            let body = html! {
                p class="text-app-text" { (t.s("song-missing", "This song isn't in the songbook.")) }
                a href="/rmhmusic/songs" class=(TEXT_BUTTON) { (t.s("song-choose", "Choose another song")) }
            };
            let title = t.s("song-missing-title", "Song not found");
            return page(s, Page { back, ..Page::titled(title) }, body);
        };
        let edit = html! {
            @if found.song.mine {
                a href={ "/rmhmusic/songs/" (self.id) "/edit" } class=(SECONDARY) { (t.s("song-edit", "Edit score")) }
            } @else if found.song.visibility == Visibility::Public {
                button type="button" data-do=(act(&msg(Msg::ReportOpen))) class=(TEXT_BUTTON) { (t.s("song-report", "Report")) }
                @if let Some(done) = self.reported {
                    p role="status" class="text-sm text-app-text-muted" { (done.words()) }
                }
                @if let Some(report) = &self.report {
                    (report.view(|m| msg(Msg::Report(m)), &msg(Msg::ReportClose)))
                }
            }
        };
        let label = t.with("song-notation-label", "The written music of {{title}}", &[("title", &found.song.title)]);
        let Some((song, moved)) = self.song(s.learner.profile().as_ref()) else {
            let body = html! {
                p class="text-app-text-muted" { (t.s("song-no-melody", "This song has no notes to play along with yet.")) }
                (sheet::score(&found.song.score, self.written_width, None, &label))
                (edit)
                (measure)
            };
            return page(s, Page { back, ..Page::titled(&found.song.title) }, body);
        };
        let loading = s.learner.state() == Load::Loading;
        let running = self.in_run();
        let change = t.s("change-input", "Change input");
        let action = html! {
            a href={ "/rmhmusic/history?song=" (super::encode(&self.id)) } class={ (SECONDARY) " max-[399px]:px-3" } {
                svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"
                    stroke-linecap="round" stroke-linejoin="round" class="h-4 w-4 shrink-0" aria-hidden="true" {
                    path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8" {}
                    path d="M3 3v5h5" {}
                    path d="M12 7v5l4 2" {}
                }
                span { (kit::use_t("music-history").s("song-history-link", "History")) }
            }
            button type="button" data-setup-button="" disabled[loading || running]
                aria-describedby=[running.then_some("rmm-song-locked")] data-do=(act(&App::Input(input::Msg::Open)))
                aria-label=(change) class={ (SECONDARY) " min-w-11 max-[399px]:px-0" } {
                (icon(Icon::Sliders, "h-4 w-4 shrink-0"))
                span aria-hidden="true" class="max-[399px]:hidden" { (change) }
            }
        };
        let body = html! {
            (self.player_body(s, &song, moved.as_deref()))
            section aria-labelledby="rmm-notation-h" class="space-y-2 pt-4" data-key="notation" {
                div class="flex flex-wrap items-center justify-between gap-2" {
                    h2 id="rmm-notation-h" class="text-sm font-semibold text-app-text" { (t.s("song-notation", "Written music")) }
                    (edit)
                }
                div class="rmm-sheet overflow-x-auto p-2" {
                    div class="space-y-2" {
                        @if let Some(listen) = &self.listen {
                            (listen.controls(false, |m| msg(Msg::Listen(m))))
                        }
                        (sheet::score(&found.song.score, self.written_width, self.listen.as_ref().and_then(|l| l.position), &label))
                        p role="status" aria-live="polite" class="sr-only" {
                            @if self.listen.as_ref().is_some_and(Playback::playing) { (t.s("pb-playing", "Playing")) }
                        }
                    }
                }
            }
            (measure)
        };
        let shell = Page { action: Some(action), back, busy: loading, wide: true, ..Page::titled(&song.title) };
        page(s, shell, body)
    }
}
