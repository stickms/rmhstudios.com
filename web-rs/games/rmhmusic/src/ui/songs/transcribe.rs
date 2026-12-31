//! `/rmhmusic/songs/transcribe`: `TranscribeScreen.tsx` and `useTranscribe.ts`. A recording and a stretch of it, its
//! notes found on this device by the library script (`device/files.rs`), and the draft saved as a private song.

use kit::js::short;
use kit::{Answer, Cx, Html, act, html};
use serde::{Deserialize, Serialize};

use super::{FIELD, file_field, instrument_name, sheet, web};
use crate::device::files::{Ask, Heard, Stage};
use crate::engine::score::schema::ScoreDoc;
use crate::engine::songs::library::Instrument;
use crate::ui::shell::{PRIMARY, Page, SECONDARY, page, t};
use crate::ui::{Msg as App, Screen, Shared, env};

const SONGS: &str = "/api/rmhmusic/songbook";
const FILE: &str = "#rmm-tr-file";
const SCORE: &str = "[data-tr-score]";
const LENGTHS: [u32; 3] = [30, 60, 120];
const DEFAULT_BPM: f64 = 100.0;

#[derive(Debug, Serialize, Deserialize)]
pub enum Msg {
    /// A file was chosen.
    File,
    Start(String),
    Length(String),
    Instrument(String),
    Source(String),
    Tempo(String),
    /// Back to the tempo heard in the recording.
    HeardTempo,
    Beats(String),
    Run,
    Cancel,
    Title(String),
    Composer(String),
    Save,
    #[serde(skip)]
    Saved(Answer),
    Measure,
}

fn msg(m: Msg) -> App {
    App::Transcribe(m)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Phase {
    #[default]
    Idle,
    Decoding,
    Ready,
    Working,
    Done,
    Error,
}

enum Why {
    Transcribe,
    Separate,
    /// The library's own sentence about the file.
    File(String),
}

pub struct Transcribe {
    phase: Phase,
    error: Option<Why>,
    /// Of the file opened last, and of the run started last.
    file: u32,
    run: u32,
    /// Whether the script holds the file's samples.
    has_audio: bool,
    duration: f64,
    start: f64,
    length: u32,
    progress: f64,
    /// `mix`, or the instrument to pull out of it.
    source: String,
    stage: Stage,
    can_separate: bool,
    instrument: Instrument,
    typed_bpm: Option<f64>,
    heard_bpm: Option<f64>,
    beats: u32,
    found: usize,
    draft: Option<ScoreDoc>,
    title: String,
    composer: String,
    saving: bool,
    save_error: Option<String>,
    width: f64,
}

impl Default for Transcribe {
    fn default() -> Self {
        Self {
            phase: Phase::Idle,
            error: None,
            file: 0,
            run: 0,
            has_audio: false,
            duration: 0.0,
            start: 0.0,
            length: LENGTHS[0],
            progress: 0.0,
            source: "mix".to_owned(),
            stage: Stage::Notes,
            can_separate: false,
            instrument: Instrument::Guitar,
            typed_bpm: None,
            heard_bpm: None,
            beats: 4,
            found: 0,
            draft: None,
            title: String::new(),
            composer: String::new(),
            saving: false,
            save_error: None,
            width: 0.0,
        }
    }
}

#[derive(Serialize)]
struct SongBody<'a> {
    title: &'a str,
    composer: &'a str,
    tags: [&'a str; 0],
    instrument: Instrument,
    score: &'a ScoreDoc,
    source: &'static str,
}

/// `Number(value) || fallback`.
fn number(value: &str, fallback: f64) -> f64 {
    value.trim().parse().ok().filter(|n: &f64| n.is_finite() && *n != 0.0).unwrap_or(fallback)
}

impl Transcribe {
    fn max_start(&self) -> f64 {
        (self.duration - 5.0).floor().max(0.0)
    }

    fn bpm(&self) -> f64 {
        self.typed_bpm.or(self.heard_bpm).unwrap_or(DEFAULT_BPM)
    }

    /// The draft follows what the member changes, with no second transcription.
    fn redraft(&self, cx: &mut Cx<App>) {
        if self.phase == Phase::Done {
            Ask::Draft { bpm: self.typed_bpm, beats: self.beats, instrument: self.instrument }.send(cx);
        }
    }

    fn run(&mut self, cx: &mut Cx<App>) {
        if !self.has_audio || matches!(self.phase, Phase::Working | Phase::Decoding) {
            return;
        }
        self.phase = Phase::Working;
        self.progress = 0.0;
        self.error = None;
        self.draft = None;
        self.run += 1;
        let stem = (self.source != "mix").then(|| self.source.clone());
        Ask::Notes { job: self.run, start: self.start, length: self.length, stem }.send(cx);
    }

    fn save(&mut self, cx: &mut Cx<App>) {
        if self.saving {
            return;
        }
        let title = self.title.trim();
        if title.is_empty() {
            self.save_error = Some(t().s("new-title-required", "Give the song a title.").to_owned());
            return;
        }
        let Some(score) = &self.draft else { return };
        self.saving = true;
        self.save_error = None;
        let body = SongBody {
            title,
            composer: self.composer.trim(),
            tags: [],
            instrument: self.instrument,
            score,
            source: "audio",
        };
        cx.send("POST", SONGS, Some(&body), |answer| msg(Msg::Saved(answer)));
    }

    fn failed(&mut self, separating: bool) {
        self.phase = Phase::Error;
        self.error = Some(if separating { Why::Separate } else { Why::Transcribe });
    }

    fn unopened(&mut self, message: Option<String>) {
        let lost = || t().s("imp-err-open", "Couldn't open that file.").to_owned();
        self.phase = Phase::Error;
        self.error = Some(Why::File(message.unwrap_or_else(lost)));
    }

    fn measure(&mut self) {
        if let Some(width) = env::width(SCORE).filter(|w| *w > 0.0) {
            self.width = width;
        }
    }
}

impl Screen for Transcribe {
    fn enter(&mut self, _: &mut Shared, cx: &mut Cx<App>) {
        Ask::Demucs.send(cx);
        web::on_resize("[data-tr-measure]");
    }

    fn files(&mut self, heard: Heard, cx: &mut Cx<App>) {
        let working = self.phase == Phase::Working;
        match heard {
            Heard::Demucs { available } => self.can_separate = available,
            Heard::AudioOpened { job, duration } if job == self.file => {
                self.has_audio = true;
                self.duration = duration;
                self.start = 0.0;
                self.phase = Phase::Ready;
            }
            Heard::AudioFailed { job, message } if job == self.file => self.unopened(message),
            Heard::Stage { job, stage } if job == self.run && working => self.stage = stage,
            Heard::Progress { job, fraction } if job == self.run && working => self.progress = fraction,
            Heard::Found { job, count } if job == self.run && working => {
                self.phase = Phase::Done;
                self.found = count;
                self.redraft(cx);
            }
            Heard::Stopped { job, cancelled, separating } if job == self.run && working => {
                if cancelled {
                    self.phase = Phase::Ready;
                } else {
                    self.failed(separating);
                }
            }
            Heard::Drafted { doc, heard, .. } if self.phase == Phase::Done => {
                self.draft = Some(doc);
                self.heard_bpm = heard;
                cx.later(0.0, msg(Msg::Measure));
            }
            Heard::Broken { ask: Ask::Audio { job, .. } } if job == self.file => self.unopened(None),
            Heard::Broken { ask: Ask::Notes { job, stem, .. } } if job == self.run && working => {
                self.failed(stem.is_some());
            }
            _ => {}
        }
    }

    fn update(&mut self, m: App, _: &mut Shared, cx: &mut Cx<App>) {
        let App::Transcribe(m) = m else { return };
        match m {
            Msg::File => {
                self.file += 1;
                self.run += 1;
                self.has_audio = false;
                (self.found, self.draft, self.typed_bpm, self.heard_bpm, self.error) = (0, None, None, None, None);
                // With no file the script stops at once, and nothing is opened.
                self.phase = if web::chosen(FILE) { Phase::Decoding } else { Phase::Idle };
                Ask::Audio { job: self.file, field: FILE.into() }.send(cx);
            }
            Msg::Start(v) => self.start = number(&v, 0.0).min(self.max_start()).max(0.0),
            Msg::Length(v) => self.length = LENGTHS.into_iter().find(|n| n.to_string() == v).unwrap_or(self.length),
            Msg::Instrument(v) => {
                self.instrument = Instrument::parse(&v).unwrap_or_default();
                self.redraft(cx);
            }
            Msg::Source(v) => self.source = v,
            Msg::Tempo(v) => {
                self.typed_bpm = Some(number(&v, DEFAULT_BPM).clamp(40.0, 240.0));
                self.redraft(cx);
            }
            Msg::HeardTempo => {
                self.typed_bpm = None;
                self.redraft(cx);
            }
            Msg::Beats(v) => {
                self.beats = v.parse().unwrap_or(self.beats);
                self.redraft(cx);
            }
            Msg::Run => self.run(cx),
            Msg::Cancel => Ask::Cancel.send(cx),
            Msg::Title(v) => self.title = v,
            Msg::Composer(v) => self.composer = v,
            Msg::Save => self.save(cx),
            Msg::Saved(answer) => {
                #[derive(Deserialize)]
                struct Made {
                    id: String,
                }
                match answer.found::<Made>() {
                    Some(made) => cx.go(&format!("/rmhmusic/songs/{}/edit", made.id)),
                    None => {
                        self.saving = false;
                        let why = t().s("new-failed", "Couldn't make the song. Try again.");
                        self.save_error = Some(why.to_owned());
                    }
                }
            }
            Msg::Measure => self.measure(),
        }
    }

    fn view(&self, s: &Shared) -> Html {
        let t = t();
        let label = "block space-y-1 text-sm font-medium text-app-text";
        let working = self.phase == Phase::Working;
        let body = html! {
            div class="rmm-measure space-y-4" {
                p class="text-sm leading-6 text-app-text-muted" {
                    (t.s("tr-intro", "Choose a recording and a stretch of it. The notes are found on your device: nothing is uploaded and there is no limit. It works best on one instrument playing alone, and the result is a guess, tab most of all, so check it in the editor."))
                }
                label class=(label) {
                    (t.s("tr-file", "Audio file"))
                    input id=(&FILE[1..]) type="file" accept="audio/*" data-change=(act(&msg(Msg::File))) class=(file_field());
                }
                @if self.phase == Phase::Decoding {
                    p role="status" data-key="decoding" class="text-sm text-app-text-muted" { (t.s("tr-decoding", "Opening the file…")) }
                }
                p role="alert" data-key="error" class="min-h-6 text-sm text-app-danger" {
                    @match &self.error {
                        Some(Why::Transcribe) => { (t.s("tr-failed", "Couldn't find the notes on this device. Try a shorter stretch.")) }
                        Some(Why::Separate) => { (t.s("tr-separate-failed", "Couldn't separate the instruments on this device. Try the whole recording instead.")) }
                        Some(Why::File(why)) => { (why) }
                        None => {}
                    }
                }
                @if self.duration > 0.0 {
                    (self.settings())
                    div data-key="run" class="flex flex-wrap items-center gap-3" {
                        button type="button" disabled[working || self.phase == Phase::Decoding] data-do=(act(&msg(Msg::Run))) class=(PRIMARY) {
                            (t.s("tr-run", "Find the notes"))
                        }
                        @if working {
                            button type="button" data-key="cancel" data-do=(act(&msg(Msg::Cancel))) class=(SECONDARY) {
                                (t.s("tr-cancel", "Cancel"))
                            }
                            progress data-key="progress" value=(short(self.progress)) max="1" aria-label=(t.s("tr-progress", "Finding the notes")) class="h-2 w-40" {}
                            span role="status" data-key="stage" class="text-sm text-app-text-muted" {
                                @match self.stage {
                                    Stage::Download => { (t.s("tr-stage-download", "Downloading the model…")) }
                                    Stage::Separate => { (t.s("tr-stage-separate", "Separating the instruments…")) }
                                    Stage::Notes => { (t.s("tr-stage-notes", "Finding the notes…")) }
                                }
                            }
                        }
                    }
                }
            }
            @if let Some(doc) = self.draft.as_ref().filter(|_| self.phase == Phase::Done) {
                div data-key="draft" class="space-y-4 pt-4" {
                    p role="status" class="text-sm text-app-text-muted" {
                        (t.count("tr-found", "Found {{count}} notes. Change the tempo or bar length above and the draft follows.", "Found {{count}} notes. Change the tempo or bar length above and the draft follows.", self.found as i64))
                    }
                    div class="rmm-sheet overflow-x-auto p-2" {
                        div data-tr-score="" {
                            (sheet::score(doc, self.width, None, t.s("tr-draft-alt", "The draft score found in the recording")))
                        }
                    }
                    form method="dialog" class="rmm-measure space-y-4" {
                        label class=(label) {
                            (t.s("new-field-title", "Title"))
                            input value=(self.title) maxlength="120" required data-input=(act(&msg(Msg::Title("$value".into())))) class=(FIELD);
                        }
                        label class=(label) {
                            (t.s("new-field-composer", "Composer"))
                            input value=(self.composer) maxlength="120" data-input=(act(&msg(Msg::Composer("$value".into())))) class=(FIELD);
                        }
                        p role="alert" class="min-h-6 text-sm text-app-danger" {
                            @if let Some(error) = &self.save_error { (error) }
                        }
                        button type="submit" disabled[self.saving] data-do=(act(&msg(Msg::Save))) class=(PRIMARY) {
                            (t.s("tr-save", "Save and open the editor"))
                        }
                    }
                }
            }
            button type="button" hidden data-tr-measure="" data-key="measure" data-do=(act(&msg(Msg::Measure))) {}
        };
        let back = Some(("/rmhmusic/songs", t.s("song-back", "All songs")));
        page(s, Page { back, wide: true, ..Page::titled(t.s("tr-title", "Transcribe a recording")) }, body)
    }
}

impl Transcribe {
    fn settings(&self) -> Html {
        let t = t();
        let label = "block space-y-1 text-sm font-medium text-app-text";
        let hint = "block text-xs font-normal text-app-text-muted";
        let bpm = self.bpm();
        html! {
            div data-key="settings" class="grid gap-4 sm:grid-cols-2" {
                label class=(label) {
                    (t.s("tr-start", "Start at (seconds)"))
                    input type="number" min="0" max=(short(self.max_start())) value=(short(self.start))
                        data-input=(act(&msg(Msg::Start("$value".into())))) class=(FIELD);
                }
                label class=(label) {
                    (t.s("tr-length", "Length"))
                    select data-change=(act(&msg(Msg::Length("$value".into())))) class=(FIELD) {
                        @for n in LENGTHS {
                            option value=(n) selected[self.length == n] {
                                (t.count("tr-seconds", "{{count}} seconds", "{{count}} seconds", i64::from(n)))
                            }
                        }
                    }
                }
                label class=(label) {
                    (t.s("new-field-instrument", "Instrument"))
                    select data-change=(act(&msg(Msg::Instrument("$value".into())))) class=(FIELD) {
                        @for i in Instrument::ALL {
                            option value=(i.name()) selected[self.instrument == i] { (instrument_name(i)) }
                        }
                    }
                }
                @if self.can_separate {
                    label data-key="source" class="block space-y-1 text-sm font-medium text-app-text sm:col-span-2" {
                        (t.s("tr-source", "Listen to"))
                        select data-change=(act(&msg(Msg::Source("$value".into())))) class=(FIELD) aria-describedby="tr-source-hint" {
                            @for (value, name) in [
                                ("mix", t.s("tr-source-mix", "The whole recording")),
                                ("other", t.s("tr-source-other", "Guitar, piano and other instruments")),
                                ("vocals", t.s("tr-source-vocals", "The voice")),
                                ("bass", t.s("tr-source-bass", "The bass")),
                            ] {
                                option value=(value) selected[self.source == value] { (name) }
                            }
                        }
                        span id="tr-source-hint" class=(hint) {
                            (t.s("tr-source-hint", "Picking one pulls it out of the mix first, on your device. The first time it downloads a 180 MB model, and it takes a few minutes for a long stretch."))
                        }
                    }
                }
                div data-key="meter" class="grid grid-cols-2 gap-4" {
                    div class="space-y-1" {
                        label class=(label) {
                            (t.s("tr-tempo", "Tempo (bpm)"))
                            input type="number" min="40" max="240" value=(short(bpm))
                                data-input=(act(&msg(Msg::Tempo("$value".into())))) class=(FIELD) aria-describedby="tr-tempo-hint";
                            span id="tr-tempo-hint" class=(hint) {
                                @match self.heard_bpm {
                                    None => { (t.s("tr-tempo-none", "Set it to the tempo you hear. It is found from the notes once they are in.")) }
                                    Some(heard) if self.typed_bpm.is_some() => {
                                        (t.with("tr-tempo-typed", "You set this. The recording sounds like {{bpm}} bpm.", &[("bpm", &short(heard))]))
                                    }
                                    Some(_) => { (t.s("tr-tempo-heard", "Heard in the recording. Change it if it sounds off, or double or halve it.")) }
                                }
                            }
                        }
                        @if let (Some(heard), true) = (self.heard_bpm, self.typed_bpm.is_some()) {
                            button type="button" data-do=(act(&msg(Msg::HeardTempo))) class="text-xs font-normal text-app-accent underline" {
                                (t.with("tr-tempo-use-heard", "Use {{bpm}} bpm", &[("bpm", &short(heard))]))
                            }
                        }
                    }
                    label class=(label) {
                        (t.s("tr-beats", "Beats per bar"))
                        select data-change=(act(&msg(Msg::Beats("$value".into())))) class=(FIELD) {
                            @for n in [2u32, 3, 4, 6] {
                                option value=(n) selected[self.beats == n] { (n) }
                            }
                        }
                    }
                }
            }
        }
    }
}
