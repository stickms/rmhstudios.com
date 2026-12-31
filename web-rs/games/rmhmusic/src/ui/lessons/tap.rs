//! `TapBeatLesson.tsx` and `RhythmReadLesson.tsx`: tap along with a count of clicks, or read a written bar, hear it and
//! tap it back. The device keeps the time; a run is dropped when sound stops or the reader looks away.

use kit::js::short;
use kit::{Html, act, html, use_t};

use super::card::raw_path;
use super::parts::{self, msg};
use super::{Activity, Ctx, Msg, ViewCtx};
use crate::device::{Command, Event, NoteEvent, SoundStatus, Source};
use crate::engine::learn::flow;
use crate::engine::learn::practice_mode::PracticeMode;
use crate::engine::machines::CompleteOutcome;
use crate::engine::machines::rhythm_reading::{self as reading, Kind};
use crate::engine::machines::tap_beat::{self as beat, BEATS, COUNT_IN};
use crate::engine::scoring::onsets::OnsetState;
use crate::engine::scoring::stars::stars_for;
use crate::engine::theory::rhythm::{
    BarWord, RhythmPattern, RhythmValue, beam_groups, beat_ms, describe_bar, meter_beats, note_beats, note_starts,
    sound_events,
};
use crate::ui::Msg as App;
use crate::ui::learner::Input;
use crate::ui::shell::{PRIMARY, SECONDARY, t};
use crate::ui::social::intl::note_list;

/// The metronome's and the pattern's ids.
const CLICKS_ID: u32 = 0x6200;
const PATTERN_ID: u32 = 0x6201;

enum Run {
    Beat(beat::State),
    Reading(Box<reading::State>, &'static [RhythmPattern]),
}

pub struct Tap {
    run: Run,
    latency: f64,
    tempo: f64,
    return_to: String,
    /// What waits for sound to wake.
    waking: bool,
    /// When each click of the run is.
    clicks: Vec<f64>,
    skipped: u32,
    /// The written note sounding.
    playing: Option<u32>,
    pad_down: f64,
}

impl Tap {
    pub fn beat(latency: f64, tempo: f64, return_to: String) -> Self {
        Self::with(Run::Beat(beat::State::default()), latency, tempo, return_to)
    }

    pub fn reading(patterns: &'static [RhythmPattern], latency: f64, return_to: String) -> Self {
        Self::with(Run::Reading(Box::default(), patterns), latency, reading::BPM, return_to)
    }

    fn with(run: Run, latency: f64, tempo: f64, return_to: String) -> Self {
        Self {
            run,
            latency,
            tempo,
            return_to,
            waking: false,
            clicks: Vec::new(),
            skipped: 0,
            playing: None,
            pad_down: -1e9,
        }
    }

    fn token(&self) -> u32 {
        match &self.run {
            Run::Beat(s) => match *s {
                beat::State::Ready => 0,
                beat::State::Preparing { token }
                | beat::State::NoAudio { token, .. }
                | beat::State::CountingIn { token, .. }
                | beat::State::Tapping { token, .. }
                | beat::State::Saving { token, .. }
                | beat::State::Saved { token, .. }
                | beat::State::Failed { token, .. }
                | beat::State::SignedOut { token, .. } => token,
            },
            Run::Reading(s, _) => s.token,
        }
    }

    /// Whether clicks are wanted.
    fn live(&self) -> bool {
        match &self.run {
            Run::Beat(s) => matches!(
                s,
                beat::State::Preparing { .. } | beat::State::CountingIn { .. } | beat::State::Tapping { .. }
            ),
            Run::Reading(s, _) => s.is_live(),
        }
    }

    fn beat_step(&mut self, event: beat::Event, c: &mut Ctx) {
        let Run::Beat(state) = &mut self.run else { return };
        for effect in state.step(event, self.latency) {
            match effect {
                beat::Effect::Prepare { .. } => self.wake(c),
                beat::Effect::StopAudio => Command::Cancel(CLICKS_ID).send(c.cx),
                beat::Effect::Complete { attempt, score, stars } => {
                    // The next run's tempo follows this score.
                    self.tempo = flow::next_tempo(self.tempo, score);
                    c.cx.store(flow::KEY, &short(self.tempo));
                    c.save(attempt, score, stars);
                }
            }
        }
    }

    fn reading_step(&mut self, event: reading::Event, c: &mut Ctx) {
        let learning = c.mode() == PracticeMode::Learning;
        let Run::Reading(state, patterns) = &mut self.run else { return };
        for effect in state.step(event, patterns, self.latency, learning) {
            match effect {
                reading::Effect::Play { .. } | reading::Effect::Prepare { .. } => self.wake(c),
                reading::Effect::StopAudio => {
                    Command::Cancel(CLICKS_ID).send(c.cx);
                    Command::Cancel(PATTERN_ID).send(c.cx);
                    self.playing = None;
                }
                reading::Effect::Complete { attempt, score, stars } => c.save(attempt, score, stars),
            }
        }
    }

    /// Sound first, then what was asked for.
    fn wake(&mut self, c: &mut Ctx) {
        match c.shared.devices.sound {
            SoundStatus::Ready | SoundStatus::Loading => self.sound(c),
            SoundStatus::Asleep => {
                self.waking = true;
                Command::Wake.send(c.cx);
            }
            SoundStatus::None => self.failed(c),
        }
    }

    fn failed(&mut self, c: &mut Ctx) {
        let token = self.token();
        match &self.run {
            Run::Beat(_) => self.beat_step(beat::Event::Prepared { token, ok: false }, c),
            Run::Reading(s, _) if s.kind == Kind::Listening => {
                self.reading_step(reading::Event::Played { token, ok: false }, c);
            }
            Run::Reading(..) => self.reading_step(reading::Event::Prepared { token, ok: false }, c),
        }
    }

    /// Starts the clicks, or the pattern to listen to.
    fn sound(&mut self, c: &mut Ctx) {
        self.waking = false;
        self.clicks.clear();
        self.skipped = 0;
        let token = self.token();
        let input = c.shared.learner.profile().map(|p| p.input);
        if input == Some(Input::Keys) {
            Command::Start(Source::Keys).send(c.cx);
        }
        match &self.run {
            Run::Beat(_) => {
                let count = (COUNT_IN + BEATS) as u32;
                Command::Metronome { id: CLICKS_ID, bpm: self.tempo, beats_per_bar: 4, count: Some(count) }.send(c.cx);
                self.beat_step(beat::Event::Prepared { token, ok: true }, c);
            }
            Run::Reading(s, patterns) => {
                let Some(pattern) = patterns.get(s.at.index) else { return };
                let meter = meter_beats(pattern.meter) as u32;
                if s.kind == Kind::Listening {
                    let clicks = sound_events(pattern)
                        .iter()
                        .map(|e| (e.start, e.notes.first().map_or(0, |&n| n as u32)))
                        .collect();
                    Command::Rhythm { id: PATTERN_ID, bpm: reading::BPM, clicks }.send(c.cx);
                } else {
                    Command::Metronome {
                        id: CLICKS_ID,
                        bpm: reading::BPM,
                        beats_per_bar: meter,
                        count: Some(2 * meter),
                    }
                    .send(c.cx);
                    self.reading_step(reading::Event::Prepared { token, ok: true }, c);
                }
            }
        }
    }

    fn lose(&mut self, c: &mut Ctx) {
        if !self.live() {
            return;
        }
        self.waking = false;
        let token = self.token();
        match self.run {
            Run::Beat(_) => self.beat_step(beat::Event::Lost { token }, c),
            Run::Reading(..) => self.reading_step(reading::Event::Lost { token }, c),
        }
    }

    fn tap(&mut self, time: f64, c: &mut Ctx) {
        if c.paused {
            return;
        }
        match self.run {
            Run::Beat(_) => self.beat_step(beat::Event::Tap { time }, c),
            Run::Reading(..) => self.reading_step(reading::Event::Tap { time }, c),
        }
    }

    fn click(&mut self, n: i32, at: f64, c: &mut Ctx) {
        let n = usize::try_from(n).unwrap_or(0);
        if self.clicks.len() == n {
            self.clicks.push(at);
        } else {
            self.skipped += 1;
        }
        c.cx.later((at - c.cx.now).max(0.0), App::Lessons(Msg::Heard(self.token(), n as u32)));
        let (last, wait) = match &self.run {
            Run::Beat(_) => ((COUNT_IN + BEATS - 1) as usize, beat::tail_ms(self.latency)),
            Run::Reading(s, patterns) => {
                let Some(pattern) = patterns.get(s.at.index) else { return };
                (reading::run_clicks(pattern) - 1, beat_ms(reading::BPM) + reading::tail_ms(self.latency))
            }
        };
        if n == last {
            c.cx.later((at + wait - c.cx.now).max(0.0), App::Lessons(Msg::Tick(self.token())));
        }
    }

    fn finish(&mut self, token: u32, c: &mut Ctx) {
        if token != self.token() {
            return;
        }
        match &self.run {
            Run::Beat(_) => {
                let beats: Vec<f64> = self.clicks.iter().skip(COUNT_IN as usize).copied().collect();
                self.beat_step(beat::finish_event(token, &beats, self.skipped), c);
            }
            Run::Reading(s, patterns) => {
                let Some(pattern) = patterns.get(s.at.index) else { return };
                let event = reading::finish_event(token, &self.clicks, self.skipped, pattern);
                self.reading_step(event, c);
            }
        }
    }
}

impl Activity for Tap {
    fn update(&mut self, m: Msg, c: &mut Ctx) {
        if c.paused {
            self.lose(c);
        }
        match m {
            // A press that ended the last run must not start the next one when it is let go.
            Msg::Start if c.cx.now - self.pad_down > 600.0 => self.beat_step(beat::Event::Start, c),
            Msg::PadDown => {
                self.pad_down = c.cx.now;
                self.tap(c.cx.now, c);
            }
            // The keyboard's press of the pad; a finger's or mouse's was taken as it went down.
            Msg::Tap if c.cx.now - self.pad_down > 600.0 => self.tap(c.cx.now, c),
            Msg::Listen => self.reading_step(reading::Event::Listen, c),
            Msg::Begin => self.reading_step(reading::Event::Begin, c),
            Msg::Next => {
                self.reading_step(reading::Event::Next, c);
                c.focus("[data-primary]");
            }
            Msg::Retry => match self.run {
                Run::Beat(_) => self.beat_step(beat::Event::Retry, c),
                Run::Reading(..) => self.reading_step(reading::Event::Retry, c),
            },
            Msg::Heard(token, n) => {
                let beat = n as i32;
                match self.run {
                    Run::Beat(_) => self.beat_step(beat::Event::Beat { token, beat }, c),
                    Run::Reading(..) => self.reading_step(reading::Event::Beat { token, beat }, c),
                }
            }
            Msg::Tick(token) => self.finish(token, c),
            _ => {}
        }
    }

    fn note(&mut self, note: NoteEvent, c: &mut Ctx) {
        if note.on && note.source != Source::Mic {
            self.tap(note.time, c);
        }
    }

    fn device(&mut self, event: &Event, c: &mut Ctx) {
        match *event {
            Event::Sound { status, .. } => {
                if self.waking && status == SoundStatus::Ready {
                    self.sound(c);
                } else if self.waking {
                    self.waking = false;
                    self.failed(c);
                } else if status != SoundStatus::Ready {
                    self.lose(c);
                }
            }
            Event::Beat { id: CLICKS_ID, beat, bar, at } => {
                let per = match &self.run {
                    Run::Beat(_) => 4,
                    Run::Reading(s, patterns) => patterns.get(s.at.index).map_or(4, |p| meter_beats(p.meter) as u32),
                };
                self.click((bar * per + beat) as i32, at, c);
            }
            Event::Skipped(CLICKS_ID) => self.skipped += 1,
            Event::RhythmNote { id: PATTERN_ID, note } => self.playing = note,
            Event::Heard(PATTERN_ID) => {
                self.playing = None;
                let token = self.token();
                self.reading_step(reading::Event::Played { token, ok: true }, c);
            }
            Event::Refused(CLICKS_ID | PATTERN_ID) => self.lose(c),
            Event::Away(_) => self.lose(c),
            _ => {}
        }
    }

    fn answered(&mut self, attempt: u32, outcome: CompleteOutcome, c: &mut Ctx) {
        match self.run {
            Run::Beat(_) => self.beat_step(beat::Event::Answered { attempt, outcome }, c),
            Run::Reading(..) => self.reading_step(reading::Event::Answered { attempt, outcome }, c),
        }
    }

    fn view(&self, c: &ViewCtx) -> Html {
        match &self.run {
            Run::Beat(s) => self.view_beat(s, c),
            Run::Reading(s, patterns) => self.view_reading(s, patterns, c),
        }
    }
}

/// The pad: Start before a run (a click, so the browser allows sound), then what is tapped.
fn pad(start: bool, label: &str, busy: bool) -> Html {
    let class = "rmm-sheet rmm-display h-full w-full text-[2rem] leading-10 text-app-text select-none transition-colors hover:bg-app-surface-hover";
    html! {
        button type="button" data-key="pad" data-focus-first="" aria-busy=[busy.then_some("true")] style="touch-action:none"
            data-do=(msg(if start { Msg::Start } else { Msg::Tap })) data-down=[(!start).then(|| act(&App::Lessons(Msg::PadDown)))]
            class=(class) {
            span data-key=(label) { (label) }
        }
    }
}

fn section(title: &str, middle: Html, lines: &[String], line_key: &str, height: &str, said: bool) -> Html {
    let box_class = format!("flex {height} flex-col items-center justify-center gap-1");
    html! {
        section class="rmm-sheet space-y-2 p-5 text-center sm:p-6" data-key="sheet" {
            h2 class="rmm-display min-h-8 text-2xl leading-8 text-app-text" { span data-key=(title) { (title) } }
            (middle)
            div class=(box_class) {
                @for (i, line) in lines.iter().enumerate() {
                    p data-key={ (line_key) "-" (i) } class="text-sm leading-5 break-words text-app-text-muted" { (line) }
                }
                p class="sr-only" aria-live="polite" {
                    @if said {
                        span class="block" { (title) }
                        @for line in lines { span class="block" { (line) } }
                    }
                }
            }
        }
    }
}

fn hits_line(key: &str, one: &'static str, other: &'static str, total: i64, vars: &[(&str, usize)]) -> String {
    let t = t();
    let mut line = t.count(key, one, other, total).replace("{{total}}", &total.to_string());
    for (name, value) in vars {
        line = line.replace(&format!("{{{{{name}}}}}"), &value.to_string());
    }
    line
}

impl Tap {
    fn view_beat(&self, s: &beat::State, c: &ViewCtx) -> Html {
        use beat::State as S;
        let t = t();
        let title = match *s {
            S::Tapping { beat, .. } if beat >= 0 => t
                .with("rhythm-tap-count", "Beat {{n}} of {{total}}", &[("n", &(beat + 1)), ("total", &BEATS)])
                .into_owned(),
            S::CountingIn { .. } | S::Tapping { .. } | S::Preparing { .. } => {
                t.s("rhythm-tap-count-in", "Count in").to_owned()
            }
            S::Saved { .. } | S::Saving { .. } => t.s("lesson-complete", "Lesson complete").to_owned(),
            S::Failed { .. } | S::SignedOut { .. } => t.s("lesson-not-saved", "Not saved yet").to_owned(),
            S::NoAudio { .. } => t.s("rhythm-tap-stopped", "Stopped").to_owned(),
            S::Ready => t.s("rhythm-tap-ready", "Ready when you are").to_owned(),
        };
        let line = match s {
            S::Ready => t.s("rhythm-tap-intro", "Four clicks count you in. Then tap along for 16 beats.").to_owned(),
            S::Preparing { .. } | S::CountingIn { .. } => t.s("rhythm-tap-listen", "Listen to the count.").to_owned(),
            S::Tapping { .. } => match c.input {
                Input::Midi => t.s("rhythm-tap-hint-midi", "Press a key on your controller on every beat."),
                Input::Keys => {
                    t.s("rhythm-tap-hint-keyboard", "Tap the pad or press a piano key (A to K) on every beat.")
                }
                Input::Mic => {
                    t.s("rhythm-tap-hint-mic", "The microphone isn't used for rhythm. Tap the pad on every beat.")
                }
                Input::Screen => t.s("rhythm-tap-hint-screen", "Tap the pad on every beat."),
            }
            .to_owned(),
            S::NoAudio { lost: true, .. } => {
                t.s("rhythm-tap-lost", "Sound stopped, so this run was dropped. Start again.").to_owned()
            }
            S::NoAudio { .. } => t.s("rhythm-tap-no-sound", "Sound isn't playing. Start to try again.").to_owned(),
            S::Saving { result, .. }
            | S::Saved { result, .. }
            | S::Failed { result, .. }
            | S::SignedOut { result, .. } => hits_line(
                "rhythm-tap-result",
                "{{hits}} of {{total}} beat on time. {{early}} early, {{late}} late.",
                "{{hits}} of {{total}} beats on time. {{early}} early, {{late}} late.",
                i64::from(BEATS),
                &[("hits", result.hits), ("early", result.early), ("late", result.late)],
            ),
        };
        let at = match *s {
            S::CountingIn { beat, .. } => (beat >= 0).then_some(beat % 4),
            S::Tapping { beat, .. } => Some((COUNT_IN + beat) % 4),
            _ => None,
        };
        let shift = format!("transform:translateX({}%);opacity:{}", at.unwrap_or(0) * 100, u8::from(at.is_some()));
        let bar = html! {
            div dir="ltr" role="img" aria-label=(t.s("rhythm-tap-bar", "A bar of four beats")) class="rmm-values flex flex-col items-center justify-center gap-3" {
                div class="grid w-full max-w-64 grid-cols-4" {
                    @for i in 0..4 {
                        span class="flex justify-center text-app-text" {
                            svg viewBox="0 0 28 20" aria-hidden="true" class="h-6 w-8" {
                                ellipse cx="14" cy="10" rx="9.5" ry="6.5" transform="rotate(-20 14 10)"
                                    fill=(if at == Some(i) { "currentColor" } else { "none" }) stroke="currentColor" stroke-width="1.6" {}
                            }
                        }
                    }
                }
                div class="relative h-1 w-full max-w-64" aria-hidden="true" {
                    span class="rmm-beat__mark absolute inset-y-0 start-0 w-1/4 bg-app-accent" style=(shift) {}
                }
            }
        };
        let answers = match *s {
            S::Saving { result, .. } => {
                parts::result(parts::Ended::Saving, Some(stars_for(result.score)), &self.return_to, "")
            }
            S::Saved { stars, .. } => parts::result(parts::Ended::Saved, Some(stars), &self.return_to, ""),
            S::Failed { result, .. } => {
                parts::result(parts::Ended::Failed, Some(stars_for(result.score)), &self.return_to, "")
            }
            S::SignedOut { result, .. } => {
                parts::result(parts::Ended::SignedOut, Some(stars_for(result.score)), &self.return_to, "")
            }
            S::Ready => pad(true, t.s("rhythm-tap-start", "Start"), false),
            S::NoAudio { .. } => pad(true, t.s("rhythm-tap-again", "Start again"), false),
            S::Tapping { .. } => pad(false, t.s("rhythm-tap-pad", "Tap"), false),
            S::Preparing { .. } | S::CountingIn { .. } => {
                pad(false, t.s("rhythm-tap-wait", "Listen"), matches!(s, S::Preparing { .. }))
            }
        };
        let said = !matches!(s, S::Tapping { .. });
        html! {
            div class="rmm-rhythm space-y-4" data-key="tap" {
                (section(&title, bar, &[line], "line", "min-h-11", said))
                div class="rmm-rhythm__answers" { (answers) }
            }
        }
    }

    fn view_reading(&self, s: &reading::State, patterns: &[RhythmPattern], c: &ViewCtx) -> Html {
        let t = use_t("music-rhythms");
        let index = s.at.index;
        let total = patterns.len();
        let pattern = patterns.get(index);
        let n = pattern.map_or(4, |p| meter_beats(p.meter) as i32);
        let beat_now = match s.kind {
            Kind::CountingIn { beat } => (beat >= 0).then_some(beat % n),
            Kind::Tapping { beat, .. } => Some((n + beat) % n),
            _ => None,
        };
        let attempt = match &s.kind {
            Kind::Feedback { attempt } => Some(attempt.as_ref()),
            _ => None,
        };
        let learning = c.mode == PracticeMode::Learning;
        let title = match s.kind {
            Kind::Saved { .. } | Kind::Saving { .. } => {
                crate::ui::shell::t().s("lesson-complete", "Lesson complete").to_owned()
            }
            Kind::Failed { .. } | Kind::SignedOut { .. } => {
                crate::ui::shell::t().s("lesson-not-saved", "Not saved yet").to_owned()
            }
            _ => t
                .with("pattern-count", "Pattern {{n}} of {{total}}", &[("n", &(index + 1)), ("total", &total)])
                .into_owned(),
        };
        let mut lines: Vec<String> = Vec::new();
        match &s.kind {
            Kind::Asking { notice } => lines.push(
                match notice {
                    Some(reading::Notice::NoAudio) => {
                        t.s("notice-no-audio", "Sound isn't playing. Press Listen to try again.")
                    }
                    Some(reading::Notice::Lost) => {
                        t.s("notice-lost", "Sound stopped, so this run was dropped. Try again.")
                    }
                    None if s.at.heard => t.s("hint-ready", "A bar of clicks counts you in. Then tap each note."),
                    None => t.s("hint-listen", "Listen to the rhythm, then tap it back."),
                }
                .to_owned(),
            ),
            Kind::Listening => lines.push(t.s("line-listening", "Listen.").to_owned()),
            Kind::Preparing | Kind::CountingIn { .. } => {
                lines.push(t.s("line-count-in", "Count in. Get ready to tap.").to_owned())
            }
            Kind::Tapping { .. } => lines.push(
                match c.input {
                    Input::Midi => {
                        t.s("hint-tap-midi", "Press a key on your controller on each note. Stay silent for rests.")
                    }
                    Input::Keys => t.s(
                        "hint-tap-keys",
                        "Tap the pad or press a piano key (A to K) on each note. Stay silent for rests.",
                    ),
                    Input::Mic => {
                        t.s("hint-tap-mic", "The microphone isn't used for rhythm. Tap the pad on each note.")
                    }
                    Input::Screen => t.s("hint-tap-screen", "Tap the pad on each note. Stay silent for rests."),
                }
                .to_owned(),
            ),
            Kind::Feedback { attempt } => {
                let a = &attempt.scored;
                let total = a.notes.len() as i64;
                let mut line = t
                    .count(
                        "fb-result",
                        "{{hits}} of {{total}} note on time. {{early}} early, {{late}} late, {{missed}} missed.",
                        "{{hits}} of {{total}} notes on time. {{early}} early, {{late}} late, {{missed}} missed.",
                        total,
                    )
                    .replace("{{total}}", &total.to_string());
                for (name, value) in [("hits", a.hits), ("early", a.early), ("late", a.late), ("missed", a.missed)] {
                    line = line.replace(&format!("{{{{{name}}}}}"), &value.to_string());
                }
                lines.push(line);
                if !a.extras.is_empty() {
                    lines.push(
                        t.count("fb-extras", "{{count}} extra tap.", "{{count}} extra taps.", a.extras.len() as i64)
                            .into_owned(),
                    );
                }
                lines.push(
                    if attempt.passed {
                        t.s("fb-passed", "That passes.")
                    } else if learning {
                        t.s("fb-again", "Not yet. Try this pattern again.")
                    } else {
                        t.s("fb-not-passed", "Not this time.")
                    }
                    .to_owned(),
                );
            }
            _ => {}
        }
        let heard = matches!(s.kind, Kind::Asking { .. }) && s.at.heard;
        let ended = |kind, score: f64, stars: Option<u8>| {
            parts::result(kind, Some(stars.unwrap_or_else(|| stars_for(score))), &self.return_to, "")
        };
        let answers = match &s.kind {
            Kind::Saving { score, .. } => ended(parts::Ended::Saving, *score, None),
            Kind::Saved { score, stars } => ended(parts::Ended::Saved, *score, Some(*stars)),
            Kind::Failed { score, .. } => ended(parts::Ended::Failed, *score, None),
            Kind::SignedOut { score } => ended(parts::Ended::SignedOut, *score, None),
            Kind::Tapping { .. } => pad(false, t.s("pad-tap", "Tap"), false),
            Kind::Feedback { attempt } => {
                let last = index + 1 >= total && (attempt.passed || !learning);
                html! {
                    div class="rmm-sheet flex h-full flex-col items-center justify-center gap-3 p-4" data-key="next" {
                        button type="button" data-primary="" data-do=(msg(Msg::Next)) class=(PRIMARY) {
                            @if last { (t.s("button-finish", "Finish")) }
                            @else if !attempt.passed && learning { (t.s("button-again", "Try again")) }
                            @else { (t.s("button-next", "Next pattern")) }
                        }
                    }
                }
            }
            Kind::Asking { .. } => {
                let tap_class = if heard { PRIMARY.to_owned() } else { format!("{SECONDARY} text-app-text-muted") };
                html! {
                    div class="rmm-sheet flex h-full flex-col items-center justify-center gap-3 p-4 sm:flex-row" data-key="ask" {
                        button type="button" data-primary=[(!heard).then_some("")] data-do=(msg(Msg::Listen)) class=(if heard { SECONDARY } else { PRIMARY }) {
                            @if heard { (t.s("button-listen-again", "Listen again")) } @else { (t.s("button-listen", "Listen")) }
                        }
                        button type="button" data-primary=[heard.then_some("")] aria-disabled=[(!heard).then_some("true")]
                            aria-describedby=[(!heard).then_some("rmm-read-locked")] data-do=(msg(Msg::Begin)) class=(tap_class) {
                            (t.s("button-tap", "Tap it"))
                        }
                        @if !heard { span id="rmm-read-locked" class="sr-only" { (t.s("button-tap-locked", "Listen to the rhythm first.")) } }
                    }
                }
            }
            Kind::Listening | Kind::Preparing | Kind::CountingIn { .. } => html! {
                div aria-busy="true" data-key="wait" class="rmm-sheet rmm-display flex h-full items-center justify-center p-4 text-2xl text-app-text-muted" {
                    @if s.kind == Kind::Listening { (t.s("pad-listening", "Listening")) }
                    @else { (t.s("pad-count-in", "Count in")) }
                }
            },
        };
        let playing = (s.kind == Kind::Listening).then_some(self.playing).flatten();
        let middle = html! {
            div class="mx-auto w-full max-w-md" {
                @if let Some(pattern) = pattern { (rhythm_bar(pattern, attempt, playing, beat_now)) }
            }
        };
        let said = !matches!(s.kind, Kind::Tapping { .. } | Kind::Listening);
        html! {
            div class="rmm-rhythm space-y-4" data-key="reading" {
                (parts::mode_toggle(c.mode))
                (section(&title, middle, &lines, "line", "min-h-16", said))
                div class="rmm-rhythm__answers" { (answers) }
            }
        }
    }
}

// ── The written bar (`RhythmBar.tsx`) ────────────────────────────────────────

const LINE_Y: f64 = 70.0;
const BAR_X0: f64 = 56.0;
const BAR_X1: f64 = 388.0;
const HEAD_RX: f64 = 8.5;
const STEM_TOP: f64 = 30.0;
const BEAM_Y: f64 = 32.0;

fn beat_x(beat: f64, beats: f64) -> f64 {
    BAR_X0 + 16.0 + beat * (BAR_X1 - BAR_X0 - 32.0) / beats
}

fn left(x: f64) -> String {
    format!("left:{}%", short(x / 400.0 * 100.0))
}

fn value_word(v: RhythmValue) -> &'static str {
    let t = use_t("music-rhythms");
    match v {
        RhythmValue::Whole => t.s("value-whole", "whole"),
        RhythmValue::Half => t.s("value-half", "half"),
        RhythmValue::Quarter => t.s("value-quarter", "quarter"),
        RhythmValue::Eighth => t.s("value-eighth", "eighth"),
    }
}

fn describe_word(w: BarWord) -> String {
    let t = use_t("music-rhythms");
    let value = value_word(w.value);
    let item = if w.count > 1 {
        t.count("bar-item-eighths", "{{count}} eighth", "{{count}} eighths", w.count as i64).into_owned()
    } else if w.rest && w.dotted {
        t.with("bar-item-dotted-rest", "dotted {{value}} rest", &[("value", &value)]).into_owned()
    } else if w.rest {
        t.with("bar-item-rest", "{{value}} rest", &[("value", &value)]).into_owned()
    } else if w.dotted {
        t.with("bar-item-dotted", "dotted {{value}}", &[("value", &value)]).into_owned()
    } else {
        value.to_owned()
    };
    if w.tied { t.with("bar-item-tied", "{{item}} tied to the next", &[("item", &item)]).into_owned() } else { item }
}

fn bar_label(p: &RhythmPattern) -> String {
    let words: Vec<String> = describe_bar(p).into_iter().map(describe_word).collect();
    let list = note_list(&words);
    let mut letters = list.chars();
    let items: String = letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default();
    let meter = p.meter.word();
    use_t("music-rhythms")
        .with("bar-description", "A bar of {{meter}}: {{items}}.", &[("meter", &meter), ("items", &items)])
        .into_owned()
}

fn rest(value: RhythmValue, x: f64) -> Html {
    let p = |d: f64| short(x + d);
    let y = |d: f64| short(LINE_Y + d);
    match value {
        RhythmValue::Whole => html! { rect x=(p(-9.0)) y=(y(0.0)) width="18" height="6" fill="currentColor" {} },
        RhythmValue::Half => html! { rect x=(p(-9.0)) y=(y(-6.0)) width="18" height="6" fill="currentColor" {} },
        RhythmValue::Quarter => {
            let d = format!(
                "M{} {} L{} {} L{} {} L{} {} C{} {} {} {} {} {}",
                p(-3.0),
                y(-22.0),
                p(4.0),
                y(-13.0),
                p(-3.0),
                y(-4.0),
                p(4.0),
                y(5.0),
                p(-6.0),
                y(5.0),
                p(-6.0),
                y(15.0),
                p(2.0),
                y(13.0)
            );
            raw_path(&d, "2.4")
        }
        RhythmValue::Eighth => html! {
            g fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" {
                path d={ "M" (p(4.0)) " " (y(-12.0)) " L" (p(-4.0)) " " (y(12.0)) } {}
                circle cx=(p(-3.0)) cy=(y(-9.0)) r="2.6" fill="currentColor" {}
            }
        },
    }
}

fn rhythm_bar(p: &RhythmPattern, attempt: Option<&reading::Attempt>, playing: Option<u32>, beat: Option<i32>) -> Html {
    let t = use_t("music-rhythms");
    let beats = meter_beats(p.meter);
    let starts = note_starts(p);
    let xs: Vec<f64> = starts.iter().map(|&s| beat_x(s, beats)).collect();
    let groups = beam_groups(p);
    let beamed = |i: usize| groups.iter().any(|g| g.contains(&i));
    let events = sound_events(p);
    let in_rest =
        |b: f64| p.notes.iter().zip(&starts).any(|(n, &s)| n.rest && b >= s && b < s + note_beats(n.value, n.dotted));
    let label = bar_label(p);
    let meter = p.meter.word();
    let (top, bottom) = meter.split_once('/').unwrap_or((meter, "4"));
    let state_word = |s: OnsetState| match s {
        OnsetState::OnTime => t.s("fb-on-time", "On time"),
        OnsetState::Early => t.s("fb-early", "Early"),
        OnsetState::Late => t.s("fb-late", "Late"),
        OnsetState::Missed => t.s("fb-missed", "Missed"),
    };
    html! {
        figure dir="ltr" class="w-full" {
            svg viewBox="0 0 400 112" role="img" aria-label=(label) focusable="false" class="block h-auto w-full text-app-text" {
                line x1="56" x2="388" y1="70" y2="70" stroke="currentColor" stroke-width="1.5" {}
                line x1="56" x2="56" y1="54" y2="86" stroke="currentColor" stroke-width="1.5" {}
                line x1="388" x2="388" y1="54" y2="86" stroke="currentColor" stroke-width="2.5" {}
                g fill="currentColor" font-family="inherit" font-weight="600" font-size="26" text-anchor="middle" {
                    text x="30" y="66" { (top) }
                    text x="30" y="92" { (bottom) }
                }
                @if let Some(x) = playing.and_then(|n| xs.get(n as usize)) {
                    line x1=(short(*x)) x2=(short(*x)) y1="30" y2="94" stroke="var(--app-accent)" stroke-width="2" {}
                }
                @for (i, note) in p.notes.iter().enumerate() {
                    @let x = xs.get(i).copied().unwrap_or(0.0);
                    @let open = matches!(note.value, RhythmValue::Whole | RhythmValue::Half);
                    @let whole = note.value == RhythmValue::Whole;
                    g class=[(playing == Some(i as u32)).then_some("text-app-accent")] {
                        @if note.rest {
                            (rest(note.value, x))
                        } @else {
                            ellipse cx=(short(x)) cy="70" rx=(short(if whole { HEAD_RX + 2.0 } else { HEAD_RX })) ry="6"
                                transform={ "rotate(-18 " (short(x)) " 70)" } fill=(if open { "none" } else { "currentColor" })
                                stroke="currentColor" stroke-width="2" {}
                            @if !whole {
                                line x1=(short(x + HEAD_RX - 1.0)) x2=(short(x + HEAD_RX - 1.0)) y1=(short(LINE_Y - 2.0))
                                    y2=(short(if beamed(i) { BEAM_Y } else { STEM_TOP })) stroke="currentColor" stroke-width="2" {}
                            }
                            @if note.value == RhythmValue::Eighth && !beamed(i) {
                                @let f = x + HEAD_RX - 1.0;
                                path d={ "M" (short(f)) " 30 C" (short(f)) " 44 " (short(f + 11.0)) " 47 " (short(f + 8.0)) " 61" }
                                    fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" {}
                            }
                        }
                        @if note.dotted { circle cx=(short(x + 17.0)) cy="62" r="2.6" fill="currentColor" {} }
                        @if note.tie_to_next {
                            @let to = xs.get(i + 1).copied().unwrap_or(x);
                            path d={ "M" (short(x + 2.0)) " 82 Q" (short((x + to) / 2.0)) " 98 " (short(to - 2.0)) " 82" }
                                fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" {}
                        }
                    }
                }
                @for g in &groups {
                    @let first = g.first().and_then(|&i| xs.get(i)).copied().unwrap_or(0.0);
                    @let last = g.last().and_then(|&i| xs.get(i)).copied().unwrap_or(0.0);
                    line x1=(short(first + HEAD_RX - 1.0)) x2=(short(last + HEAD_RX - 1.0)) y1="32" y2="32" stroke="currentColor" stroke-width="5" {}
                }
            }
            div aria-hidden="true" class="relative h-6 text-xs text-app-text-muted" {
                @for b in 0..beats as i32 {
                    span class={ "absolute top-0 -translate-x-1/2 border-b-2 px-1 leading-5 " (if beat == Some(b) { "border-app-accent text-app-text" } else { "border-transparent" }) }
                        style=(left(beat_x(f64::from(b), beats))) { (b + 1) }
                }
            }
            div class="relative h-6 text-xs leading-6" {
                @if let Some(attempt) = attempt {
                    @for (event, n) in events.iter().zip(&attempt.scored.notes) {
                        @let tone = match n.state { OnsetState::OnTime => "font-medium text-app-accent", OnsetState::Missed => "text-app-danger", _ => "text-app-text" };
                        span class={ "absolute top-0 -translate-x-1/2 whitespace-nowrap " (tone) } style=(left(beat_x(event.start, beats))) {
                            (state_word(n.state))
                        }
                    }
                }
            }
            div class="relative h-6 text-xs leading-6" {
                @if let Some(attempt) = attempt {
                    @for &b in &attempt.extra_beats {
                        span class="absolute top-0 -translate-x-1/2 whitespace-nowrap text-app-text-muted" style=(left(beat_x(b.clamp(0.0, beats), beats))) {
                            @if in_rest(b) { (t.s("fb-extra-rest", "Tap in a rest")) } @else { (t.s("fb-extra", "Extra tap")) }
                        }
                    }
                }
            }
        }
    }
}
