//! `/rmhmusic/lesson/$lessonId` and `/rmhmusic/practice`: `LessonScreen.tsx`, `PracticeLesson.tsx` and the activities
//! behind them. The screen here is the page around one activity; it saves what the activity finishes with.

pub(crate) mod card;
mod chords;
mod ear;
mod find;
mod first;
mod flash;
mod fret;
mod hear;
mod intervals;
mod keys;
mod match_note;
pub(crate) mod parts;
mod play_chord;
mod quiz;
mod rhythm;
mod scale;
mod tap;

use kit::cx::Answer;
use kit::{Cx, Html, Key, act, html};
use serde::{Deserialize, Serialize};

use self::parts::{bar, msg, skeleton_line, skeleton_sheet};
use super::learner::{self, Change, Input, Instrument, Load, Profile};
use super::shell::{Icon, PRIMARY, Page, SECONDARY, icon, page, t};
use super::{Msg as App, Screen, Shared, input};
use crate::device::{Command, Event, InstrumentId, NoteEvent, Phase, Source};
use crate::engine::content::decks::{Card, build_session, deck, voice_deck};
use crate::engine::content::path::{VOICE_RANGE_DECK, get_lesson, needs_voice_range};
use crate::engine::content::practice::{
    self, CardRow, PRACTICE_CARDS, RememberedCard, build_practice_session, build_weak_session, completed_lesson_ids,
    new_cards_left, practice_decks, state_from_row,
};
use crate::engine::content::rhythm_patterns::rhythm_reading_patterns;
use crate::engine::content::tables::{Lesson, LessonMode};
use crate::engine::learn::activity_clock::ActivityClock;
use crate::engine::learn::ear_review::{EarKind, EarName, build_ear_session};
use crate::engine::learn::flow;
use crate::engine::learn::interval_review::build_interval_session;
use crate::engine::learn::practice_mode::PracticeMode;
use crate::engine::learn::schemas::{self, VoiceRange};
use crate::engine::machines::learn_data::{Body, CompleteOutcome, Row};
use crate::engine::machines::play_scale as play_scale_machine;
use crate::engine::machines::rhythm as rhythm_machine;
use crate::engine::machines::{ear as ear_machine, play_chord as play_chord_machine};
use crate::engine::machines::{find_note as find_machine, match_note as match_machine};
use crate::engine::machines::{key_signature, session, staff_chords, staff_intervals};
use crate::engine::scoring::stars::{score_from, stars_for};
use crate::engine::theory::clef::Clef;
use crate::engine::theory::staff_intervals::staff_interval_lesson;
use crate::engine::voice::{StaffCardRange, staff_card_range, voice_reading};

const COMPLETE_URL: &str = "/api/rmhmusic/learn/lesson-complete";
const CARDS_URL: &str = "/api/rmhmusic/learn/cards";
/// Cards in one lesson.
const SESSION_CARDS: usize = 10;

/// What happens in a lesson. Each activity reads those that are its own.
#[derive(Debug, Serialize, Deserialize)]
pub enum Msg {
    /// A letter button, A to G by its place.
    Letter(u8),
    Sign(i32),
    /// An answer button, by its place.
    Choice(u8),
    /// One of a chord's parts: which row, which button.
    Pick(u8, u8),
    Check,
    Hear,
    HearAnswer,
    /// An arrow key on the fretboard.
    Arrow(u8),
    /// The tap pad: Start, a press from the keyboard, a finger or mouse going down.
    Start,
    Tap,
    PadDown,
    /// Read rhythms: hear the bar, then tap it.
    Listen,
    Begin,
    /// A click of the run is heard: the run's token and the click's number.
    Heard(u32, u32),
    /// Starts the chosen microphone or MIDI.
    StartInput,
    /// A wait is over; which one.
    Tick(u32),
    Next,
    Retry,
    Mode(String),
    /// The cards or the profile did not load.
    Reload,
    #[serde(skip)]
    Saved(u32, Answer),
    #[serde(skip)]
    Cards(Answer),
}

/// What an activity is given while it acts.
pub struct Ctx<'a> {
    pub shared: &'a Shared,
    pub cx: &'a mut Cx<App>,
    /// The setup dialog is open over the lesson: nothing answers.
    pub paused: bool,
    /// Finished: the attempt, its score and stars, to be saved.
    saves: Vec<(u32, f64, u8)>,
}

impl Ctx<'_> {
    pub fn mode(&self) -> PracticeMode {
        mode_of(self.shared)
    }

    pub fn complete(&mut self, effect: session::Effect) {
        let session::Effect::Complete { attempt, score, stars } = effect;
        self.save(attempt, score, stars);
    }

    pub fn save(&mut self, attempt: u32, score: f64, stars: u8) {
        self.saves.push((attempt, score, stars));
    }

    /// After the page is redrawn, the keyboard goes where the lesson goes on.
    pub fn focus(&mut self, selector: &'static str) {
        self.cx.focus(selector);
    }
}

/// What an activity's view is drawn from.
pub struct ViewCtx<'a> {
    pub shared: &'a Shared,
    pub input: Input,
    pub mode: PracticeMode,
}

pub trait Activity {
    /// Once, as the lesson comes on screen.
    fn start(&mut self, _c: &mut Ctx) {}
    fn update(&mut self, msg: Msg, c: &mut Ctx);
    /// A note from whatever the learner plays on.
    fn note(&mut self, _note: NoteEvent, _c: &mut Ctx) {}
    /// Anything else the device says.
    fn device(&mut self, _event: &Event, _c: &mut Ctx) {}
    /// How a save went.
    fn answered(&mut self, attempt: u32, outcome: CompleteOutcome, c: &mut Ctx);
    fn key(&self, _key: &Key, _input: Input, _keys_active: bool) -> Option<Msg> {
        None
    }
    fn view(&self, c: &ViewCtx) -> Html;
    /// Practice: every card answered, for its reviews.
    fn reviews(&self) -> Vec<schemas::ReviewInput> {
        Vec::new()
    }
}

/// The noteheads of a finished session.
mod ended {
    use super::{score_from, stars_for};

    pub fn stars(saved: Option<u8>, correct: u32, total: u32) -> u8 {
        saved.unwrap_or_else(|| stars_for(score_from(f64::from(correct), f64::from(total))))
    }
}

fn mode_of(s: &Shared) -> PracticeMode {
    let stored = s.learner.profile().and_then(|p| p.practice_mode);
    stored.as_deref().and_then(PracticeMode::parse).unwrap_or(PracticeMode::Learning)
}

fn voice_range_of(p: &Profile) -> Option<VoiceRange> {
    p.voice_range.as_ref().and_then(|r| r.as_deref()).and_then(VoiceRange::parse)
}

fn schema_instrument(i: Instrument) -> schemas::Instrument {
    match i {
        Instrument::Piano => schemas::Instrument::Piano,
        Instrument::Guitar => schemas::Instrument::Guitar,
        Instrument::Voice => schemas::Instrument::Voice,
    }
}

/// The activity of a lesson, for the lessons Rust draws.
fn activity(
    lesson: &'static Lesson,
    profile: &Profile,
    tempo: Option<&str>,
    cx: &mut Cx<App>,
) -> Option<Box<dyn Activity>> {
    let back = format!("/rmhmusic/lesson/{}", lesson.id);
    let cx_clock = cx.clock;
    let mut rand = || cx.random();
    match lesson.mode {
        LessonMode::StaffFlashcards => {
            let named = lesson.deck?;
            // A singer's staff lesson deals from their range's deck.
            let deck = if named.0 == VOICE_RANGE_DECK {
                voice_deck(voice_range_of(profile).unwrap_or(VoiceRange::Alto))
            } else {
                deck(&named)?
            };
            let cards = build_session(deck, SESSION_CARDS, &mut rand);
            let done = || t().s("lesson-complete", "Lesson complete");
            Some(Box::new(flash::Flash::new(cards, deck.octave_clef, deck.low_card, done, back)))
        }
        LessonMode::KeySignature => {
            let mode = key_signature::lesson_mode(&lesson.id);
            let cards = key_signature::questions(&lesson.id, &mut rand);
            Some(Box::new(quiz::Quiz::new(keys::Keys { mode }, session::State::new(cards), back)))
        }
        LessonMode::StaffIntervals => {
            // A direct visit has no remembered cards yet: the plain, evenly spread deal.
            let setting = staff_interval_lesson(&lesson.id)?;
            let cards = build_interval_session(&setting, &[], cx_clock, staff_intervals::QUESTION_COUNT, &mut rand);
            let kind = intervals::Intervals { tier: setting.tier, pool: setting.pool.clone() };
            Some(Box::new(quiz::Quiz::new(kind, session::State::new(cards), back)))
        }
        LessonMode::StaffChords => {
            let setting = staff_chords::lesson(&lesson.id)?;
            // The bass staff is the piano's.
            let bass = profile.instrument == Instrument::Piano;
            let cards = staff_chords::questions(&lesson.id, bass, &mut rand, staff_chords::QUESTION_COUNT);
            Some(Box::new(quiz::Quiz::new(chords::Chords::new(setting), session::State::new(cards), back)))
        }
        LessonMode::RhythmBasics => match rhythm_machine::activity(&lesson.id)? {
            rhythm_machine::Activity::Values => {
                let cards = rhythm_machine::deal_values(&mut rand);
                Some(Box::new(quiz::Quiz::new(rhythm::Values, session::State::new(cards), back)))
            }
            rhythm_machine::Activity::Meter => {
                let cards = rhythm_machine::deal_meters(rhythm_machine::METER_QUESTIONS, &mut rand);
                Some(Box::new(quiz::Quiz::new(rhythm::Meters::default(), rhythm_machine::meter_initial(cards), back)))
            }
            rhythm_machine::Activity::Tap => {
                let latency = profile.latency_ms as f64;
                Some(Box::new(tap::Tap::beat(latency, flow::read_tempo(tempo), back)))
            }
        },
        LessonMode::EarInterval | LessonMode::EarChord => {
            let chord = lesson.mode == LessonMode::EarChord;
            let kind = if chord { EarKind::Chord } else { EarKind::Interval };
            let entry: Vec<&str> = lesson.pool.map_or_else(Vec::new, |p| p.iter().map(|n| n.0).collect());
            let pool = ear_machine::pool(chord, &entry);
            let names: Vec<EarName> = pool.iter().filter_map(|n| EarName::parse(kind, n)).collect();
            let dealt = build_ear_session(kind, &names, &[], cx_clock, ear_machine::QUESTION_COUNT, &mut rand);
            let questions = dealt.iter().map(ear::question).collect();
            let sound = sound_of(Some(lesson.mode), profile);
            Some(Box::new(quiz::Quiz::new(ear::Ear::new(chord, &pool, sound), ear_machine::initial(questions), back)))
        }
        LessonMode::PlayChord => {
            let cards = play_chord_machine::questions(&lesson.id, &mut rand);
            Some(Box::new(quiz::Quiz::new(play_chord::PlayChord::default(), session::State::new(cards), back)))
        }
        LessonMode::MatchNote | LessonMode::SingInterval => {
            let range = voice_range_of(profile).unwrap_or(VoiceRange::Alto);
            let singer = profile.instrument == Instrument::Voice;
            let targets = if lesson.mode == LessonMode::SingInterval {
                let pool: Vec<&str> = lesson.pool.map_or_else(Vec::new, |p| p.iter().map(|n| n.0).collect());
                match_machine::sing_targets(&pool, range, match_machine::TARGET_COUNT, &mut rand)
            } else {
                let pool = match_machine::pool(&lesson.id, singer.then_some(range));
                find_machine::deal(&pool, match_machine::TARGET_COUNT, &mut rand)
                    .into_iter()
                    .map(|t| match_machine::Target { midi: t.midi, from: None, interval: None })
                    .collect()
            };
            let sound = sound_of(Some(lesson.mode), profile);
            Some(Box::new(match_note::Match::new(targets, profile.instrument, range, sound, back)))
        }
        LessonMode::KeyboardMap | LessonMode::Fretboard | LessonMode::GrandStaffFind => {
            let mode = match lesson.mode {
                LessonMode::Fretboard => "fretboard",
                LessonMode::GrandStaffFind => "grand-staff-find",
                _ => "keyboard-map",
            };
            let guitar = profile.instrument == Instrument::Guitar && mode != "grand-staff-find";
            let pool = find_machine::pool(mode, guitar);
            let targets = find_machine::deal(&pool, find_machine::TARGET_COUNT, &mut rand);
            let sound = sound_of(Some(lesson.mode), profile);
            let kind = find::Find { mode, guitar, sound, board: fret::Board::default() };
            Some(Box::new(quiz::Quiz::new(kind, session::State::new(targets), back)))
        }
        LessonMode::PlayScale => {
            let guitar = profile.instrument == Instrument::Guitar;
            let cards = play_scale_machine::questions(&lesson.id, guitar);
            let sound = sound_of(Some(lesson.mode), profile);
            Some(Box::new(quiz::Quiz::new(scale::Scale::new(guitar, sound), session::State::new(cards), back)))
        }
        LessonMode::PlayNote => {
            let singer = profile.instrument == Instrument::Voice;
            let reading = voice_range_of(profile).filter(|_| singer).map(voice_reading);
            let clef = reading.as_ref().map_or(Clef::Treble, |r| r.clef);
            let octave = reading.is_some_and(|r| r.octave_clef);
            Some(Box::new(first::First::new(clef, octave, back)))
        }
        LessonMode::RhythmReading => {
            let patterns = rhythm_reading_patterns(&lesson.id)?;
            Some(Box::new(tap::Tap::reading(patterns, profile.latency_ms as f64, back)))
        }
    }
}

/// The line under the keys: the computer keys' notes, or how the chosen microphone or MIDI stands
/// (`FindNoteLesson`'s `DeviceLine`).
pub fn device_line(c: &ViewCtx) -> Html {
    let t = t();
    let link = "inline-flex min-h-11 items-center gap-2 rounded-app-sm text-sm font-medium text-app-accent underline decoration-1 underline-offset-4 transition-colors hover:text-app-accent-hover";
    let body = match c.input {
        Input::Screen => html! {},
        Input::Keys => html! { (t.s("find-keys-line", "Keys A to K on your computer play C4 to C5.")) },
        Input::Mic | Input::Midi => match c.shared.devices.phase(c.input.source()) {
            Phase::Active if c.input == Input::Mic => {
                html! { (t.s("first-note-listening-mic", "Listening to your microphone.")) }
            }
            Phase::Active => html! { (t.s("first-note-listening-midi", "Listening to your MIDI controller.")) },
            Phase::Starting => html! { (t.s("input-starting", "Starting…")) },
            Phase::Failed(_) => html! { (t.s("find-start-failed", "Couldn't start it. Change input shows why.")) },
            Phase::Idle => html! {
                button type="button" data-do=(msg(Msg::StartInput)) class=(link) {
                    @if c.input == Input::Mic { (t.s("find-start-mic", "Turn on the microphone")) }
                    @else { (t.s("find-start-midi", "Connect your MIDI controller")) }
                }
            },
        },
    };
    let button = matches!(c.input, Input::Mic | Input::Midi) && c.shared.devices.phase(c.input.source()) == Phase::Idle;
    html! {
        div class="rmm-find__device flex items-center justify-center text-center" {
            @if button { (body) } @else if c.input != Input::Screen { p class="text-sm leading-5 text-app-text-muted" { (body) } }
        }
    }
}

/// Whether the lesson's notes are sounded with the learner's instrument.
fn pitched(mode: LessonMode) -> bool {
    !matches!(
        mode,
        LessonMode::RhythmBasics
            | LessonMode::RhythmReading
            | LessonMode::KeySignature
            | LessonMode::StaffIntervals
            | LessonMode::StaffChords
    )
}

/// The sound a lesson of this mode plays: a lesson of chords keeps to a sound that plays them.
fn sound_of(mode: Option<LessonMode>, profile: &Profile) -> InstrumentId {
    let chosen = profile.sound();
    if matches!(mode, Some(LessonMode::EarChord | LessonMode::PlayChord)) && !chosen.plays_chords() {
        crate::device::catalog::default_sound(profile.instrument == Instrument::Guitar)
    } else {
        chosen
    }
}

#[derive(Default)]
struct Practice {
    weak: bool,
    rows: Vec<CardRow>,
    /// None until the cards' answer; then whether it was one, and if not whether signed out.
    loaded: Option<Result<(), bool>>,
    /// Dealt once; empty when nothing is due or new.
    dealt: bool,
    nothing: bool,
    new_left: Option<usize>,
}

#[derive(Default)]
pub struct Lessons {
    lesson: Option<&'static Lesson>,
    practice: Option<Practice>,
    activity: Option<Box<dyn Activity>>,
    clock: ActivityClock,
    /// The input and what sounds, as they stood after the last message.
    input: Input,
    keys_active: bool,
    echo: Option<(bool, InstrumentId)>,
}

impl Lessons {
    pub fn lesson(id: &str) -> Self {
        Self { lesson: get_lesson(id), ..Self::default() }
    }

    pub fn practice(weak: bool) -> Self {
        Self { practice: Some(Practice { weak, ..Practice::default() }), ..Self::default() }
    }

    fn ask_cards(cx: &mut Cx<App>) {
        cx.get(CARDS_URL, |answer| App::Lessons(Msg::Cards(answer)));
    }

    /// Runs the activity, then saves what it finished with.
    fn with(&mut self, shared: &Shared, cx: &mut Cx<App>, run: impl FnOnce(&mut dyn Activity, &mut Ctx)) {
        let Some(activity) = &mut self.activity else { return };
        let mut c = Ctx { shared, cx, paused: shared.setup.open, saves: Vec::new() };
        run(activity.as_mut(), &mut c);
        let saves = c.saves;
        for (attempt, score, stars) in saves {
            self.save(attempt, score, stars, cx);
        }
    }

    fn save(&mut self, attempt: u32, score: f64, stars: u8, cx: &mut Cx<App>) {
        // The session is over: the result needs no microphone.
        Command::Stop(Source::Mic).send(cx);
        let duration = self.clock.activity_duration_ms(cx.now);
        let then = move |answer| App::Lessons(Msg::Saved(attempt, answer));
        if self.practice.is_some() {
            #[derive(Serialize)]
            #[serde(rename_all = "camelCase")]
            struct Batch {
                reviews: Vec<schemas::ReviewInput>,
                #[serde(skip_serializing_if = "Option::is_none")]
                duration_ms: Option<i64>,
            }
            let reviews = self.activity.as_ref().map(|a| a.reviews()).unwrap_or_default();
            let body = Batch { reviews, duration_ms: duration.map(|d| d as i64) };
            cx.send("POST", CARDS_URL, Some(&body), then);
        } else if let Some(lesson) = self.lesson {
            let mut body = Body::new(&lesson.id, f64::from(stars), score);
            body.duration_ms = duration.map(|d| d as i64);
            cx.send("POST", COMPLETE_URL, Some(&body), then);
        }
    }

    fn outcome(&mut self, answer: Answer, shared: &mut Shared) -> CompleteOutcome {
        #[derive(Deserialize)]
        struct Rows {
            progress: Vec<Row>,
        }
        #[derive(Deserialize)]
        struct Cards {
            #[serde(rename = "cards")]
            _cards: Vec<CardRow>,
        }
        if answer.status == 401 {
            shared.learner.expired = true;
            return CompleteOutcome::Unauthorized;
        }
        let saved = if self.practice.is_some() {
            answer.found::<Cards>().is_some()
        } else {
            answer.found::<Rows>().is_some_and(|rows| {
                shared.learner.progress = rows
                    .progress
                    .into_iter()
                    .map(|r| learner::ProgressRow {
                        lesson_id: r.lesson_id,
                        stars: r.stars,
                        best_score: r.best_score,
                        completed_at: r.completed_at,
                    })
                    .collect();
                true
            })
        };
        if saved {
            self.clock.end_activity();
            shared.learner.expired = false;
            CompleteOutcome::Saved
        } else {
            CompleteOutcome::Failed
        }
    }

    /// Deals the lesson or the practice once the profile (and the cards) are there.
    fn deal(&mut self, shared: &Shared, cx: &mut Cx<App>) {
        if self.activity.is_some() || shared.learner.state() != Load::Ready {
            return;
        }
        let Some(profile) = shared.learner.profile() else { return };
        let range = voice_range_of(&profile);
        if let Some(p) = &mut self.practice {
            if p.dealt || p.loaded != Some(Ok(())) {
                return;
            }
            p.dealt = true;
            let rows: Vec<RememberedCard> = p
                .rows
                .iter()
                .map(|r| RememberedCard { card_id: r.card_id.clone(), state: state_from_row(r) })
                .collect();
            let range = range.filter(|_| profile.instrument == Instrument::Voice);
            let now = cx.clock;
            let left = new_cards_left(&p.rows, now, profile.new_per_day.unwrap_or(10) as f64);
            p.new_left = Some(left);
            let cards: Vec<Card> = if p.weak {
                build_weak_session(&rows, now, PRACTICE_CARDS)
            } else {
                let progress: Vec<practice::ProgressRow> = shared
                    .learner
                    .progress
                    .iter()
                    .map(|r| practice::ProgressRow {
                        lesson_id: r.lesson_id.clone(),
                        completed_at: r.completed_at.clone(),
                    })
                    .collect();
                let decks =
                    practice_decks(schema_instrument(profile.instrument), range, &completed_lesson_ids(&progress));
                build_practice_session(&rows, &decks, now, &mut || cx.random(), PRACTICE_CARDS, Some(left))
            };
            p.nothing = cards.is_empty();
            if !p.nothing {
                let octave = range.is_some_and(|r| voice_reading(r).octave_clef);
                let low = range.is_some_and(|r| staff_card_range(r) == StaffCardRange::Low);
                let done = || t().s("practice-done", "Practice done");
                let flash = flash::Flash::new(cards, octave, low, done, "/rmhmusic/practice".into()).without_stars();
                self.activity = Some(Box::new(flash));
                self.clock.begin_activity(cx.now);
            }
        } else if let Some(lesson) = self.lesson {
            if needs_voice_range(Some(lesson)) && profile.instrument == Instrument::Voice && range.is_none() {
                return;
            }
            self.activity = activity(lesson, &profile, shared.tempo.as_deref(), cx);
        }
        if self.activity.is_some() {
            let mode = self.lesson.map(|l| l.mode);
            // One sound session for the page: the samples load, else the plain tone.
            if mode.is_none_or(pitched) {
                Command::Session(Some(sound_of(mode, &profile))).send(cx);
            }
            self.with(shared, cx, |a, c| a.start(c));
        }
    }

    /// Learner's own notes on the screen and computer keys are sounded, unless a dialog is over the lesson.
    fn echo(&mut self, shared: &Shared, cx: &mut Cx<App>) {
        if self.activity.is_none() {
            return;
        }
        let Some(profile) = shared.learner.profile() else { return };
        let mode = self.lesson.map(|l| l.mode);
        if !mode.is_none_or(pitched) {
            return;
        }
        let now = (!shared.setup.open, sound_of(mode, &profile));
        if self.echo != Some(now) {
            self.echo = Some(now);
            Command::Echo { on: now.0, instrument: Some(now.1) }.send(cx);
        }
    }

    fn signed_out(&self) -> Html {
        let t = t();
        let back = self.lesson.map_or("/rmhmusic/practice".to_owned(), |l| format!("/rmhmusic/lesson/{}", l.id));
        html! {
            div role="alert" class="rmm-sheet space-y-3 p-5" {
                p class="text-app-text" { (t.s("error-signed-out", "Your session ended. Sign in again to continue.")) }
                a href={ "/login?callbackURL=" (back) } class=(PRIMARY) { (t.s("sign-in", "Sign in")) }
            }
        }
    }

    fn failed(&self, words: &str) -> Html {
        html! {
            div role="alert" class="rmm-sheet space-y-3 p-5" {
                p class="text-app-text" { (words) }
                button type="button" data-do=(msg(Msg::Reload)) class=(PRIMARY) { (t().s("retry", "Try again")) }
            }
        }
    }

    fn view_ctx<'a>(&self, shared: &'a Shared) -> ViewCtx<'a> {
        ViewCtx { shared, input: shared.learner.profile().map_or(Input::Screen, |p| p.input), mode: mode_of(shared) }
    }

    fn action(&self, hidden: bool) -> Html {
        let t = t();
        let label = t.s("change-input", "Change input");
        html! {
            div class=[hidden.then_some("invisible")] inert[hidden] {
                button type="button" data-do=(act(&App::Input(input::Msg::Open))) aria-label=(label)
                    class={ (SECONDARY) " min-w-11 max-[399px]:px-0" } {
                    (icon(Icon::Sliders, "h-4 w-4 shrink-0"))
                    span aria-hidden="true" class="max-[399px]:hidden" { (label) }
                }
            }
        }
    }

    fn view_practice(&self, p: &Practice, shared: &Shared) -> Html {
        let t = t();
        let state = shared.learner.state();
        let signed_out = matches!(state, Load::Failed { unauthorized: true }) || p.loaded == Some(Err(true));
        let failed = matches!(state, Load::Failed { .. }) || p.loaded == Some(Err(false));
        let mut loading = false;
        let body = if let Some(activity) = &self.activity {
            activity.view(&self.view_ctx(shared))
        } else if p.nothing {
            html! {
                div class="rmm-sheet space-y-3 p-5" {
                    p class="text-app-text-muted" {
                        @if p.weak {
                            (t.s("practice-weak-none", "No weak spots yet. Answer a few cards in Practice first."))
                        } @else {
                            (t.s("practice-nothing-due", "Nothing to practise right now. Come back when a card is due."))
                        }
                    }
                    @if !p.weak && p.new_left == Some(0) {
                        p class="text-app-text-muted" {
                            (t.s("practice-new-used", "You've added today's new cards.")) " "
                            a href="/rmhmusic/insights"
                                class="inline-flex min-h-11 items-center gap-2 rounded-app-sm text-sm font-medium text-app-accent underline decoration-1 underline-offset-4 transition-colors hover:text-app-accent-hover" {
                                (t.s("practice-raise-limit", "Change the daily limit"))
                            }
                        }
                    }
                    a href="/rmhmusic" class=(PRIMARY) { (t.s("lesson-back-to-path", "Back to your lessons")) }
                }
            }
        } else if signed_out {
            self.signed_out()
        } else if failed {
            self.failed(t.s("practice-load-failed", "Couldn't load your practice cards."))
        } else {
            loading = true;
            skeleton(Some(LessonMode::StaffFlashcards), None)
        };
        let title = if p.weak { t.s("practice-weak-title", "Weak spots") } else { t.s("practice", "Practice") };
        let hidden = self.activity.is_none() && !loading;
        let mut frame = Page::titled(title);
        frame.busy = loading;
        frame.action = Some(self.action(hidden));
        page(shared, frame, html! { div { (body) } })
    }

    fn view_lesson(&self, shared: &Shared) -> Html {
        let t = t();
        let Some(lesson) = self.lesson else {
            let body = html! {
                div class="rmm-sheet space-y-3 p-5" {
                    p class="text-app-text-muted" {
                        (t.s("lesson-unavailable-body", "This lesson isn't ready yet. Pick another one from your learning path."))
                    }
                    a href="/rmhmusic" class=(PRIMARY) { (t.s("lesson-back-to-path", "Back to your lessons")) }
                }
            };
            return page(shared, Page::titled(t.s("lesson-unavailable-title", "Not available yet")), body);
        };
        let state = shared.learner.state();
        let profile = shared.learner.profile();
        let no_range = profile.as_ref().is_some_and(|p| {
            p.instrument == Instrument::Voice && voice_range_of(p).is_none() && needs_voice_range(Some(lesson))
        });
        let body = if let Some(activity) = &self.activity {
            activity.view(&self.view_ctx(shared))
        } else if state == Load::Ready && no_range {
            html! {
                div class="rmm-sheet space-y-3 p-5" {
                    p class="text-app-text-muted" {
                        (t.s("voice-choose-first", "Choose your voice first: this lesson uses the notes you can sing."))
                    }
                    button type="button" data-do=(act(&App::Input(input::Msg::Open))) class=(PRIMARY) {
                        (t.s("voice-choose-link", "Choose your voice"))
                    }
                }
            }
        } else if let Load::Failed { unauthorized: true } = state {
            self.signed_out()
        } else if let Load::Failed { .. } = state {
            self.failed(t.s("error-lesson-load", "Couldn't load this lesson."))
        } else {
            skeleton(Some(lesson.mode), Some(lesson))
        };
        let failed = matches!(state, Load::Failed { .. }) && self.activity.is_none();
        let mut frame = Page::titled(&lesson.title);
        frame.busy = matches!(state, Load::Loading) && self.activity.is_none();
        frame.action = Some(self.action(failed));
        let guitar_on_bass = profile.is_some_and(|p| p.instrument == Instrument::Guitar)
            && lesson.unit.0 == crate::engine::content::path::BASS_CLEF_UNIT_ID;
        let body = html! {
            div {
                @if guitar_on_bass {
                    p class="mb-4 text-center text-sm leading-5 text-app-text-muted" {
                        (kit::use_t("bass-clef").s("guitar-note", "This unit is for piano. Guitar music is written in the treble clef, an octave above where it sounds, so you can skip it."))
                    }
                }
                (body)
            }
        };
        page(shared, frame, body)
    }
}

/// The loading placeholder: the lesson's own boxes.
fn skeleton(mode: Option<LessonMode>, _lesson: Option<&Lesson>) -> Html {
    if mode == Some(LessonMode::StaffFlashcards) {
        return html! {
            div aria-hidden="true" class="rmm-flash space-y-4" {
                (skeleton_sheet(html! {
                    div class=(card::STAFF_BOX) { (bar("aspect-[200/102] w-full")) div class="h-9" {} }
                    (skeleton_line("h-11"))
                }))
                div class="rmm-flash__answers" {
                    div class="rmm-flash__letters" { @for _ in 0..7 { (bar("h-full w-full")) } }
                    div class="rmm-input-region" { (bar("h-full w-full")) }
                }
            }
        };
    }
    html! {
        div aria-hidden="true" class="space-y-4" {
            (skeleton_sheet(html! {
                div class="h-15" { (bar("mx-auto h-5 w-56 max-w-full")) }
                div class="mx-auto w-full max-w-64 pt-2" { (bar("aspect-[200/132] w-full")) div class="min-h-9" {} }
            }))
            div class="rmm-input-region" { (bar("h-full w-full")) }
        }
    }
}

impl Screen for Lessons {
    fn enter(&mut self, _shared: &mut Shared, cx: &mut Cx<App>) {
        if self.practice.is_some() {
            Self::ask_cards(cx);
        } else {
            // The lesson is open: its length, for the practice log, counts from here.
            self.clock.begin_activity(cx.now);
        }
    }

    fn update(&mut self, msg: App, shared: &mut Shared, cx: &mut Cx<App>) {
        let App::Lessons(msg) = msg else { return };
        match msg {
            Msg::Mode(mode) => {
                if PracticeMode::parse(&mode).is_some() {
                    cx.store_json(crate::engine::learn::practice_mode::PRACTICE_MODE_STORAGE_KEY, &mode);
                    shared.learner.change(Change::PracticeMode(mode), cx, App::Learner);
                }
            }
            Msg::Reload => {
                shared.learner.load(cx, App::Learner);
                if let Some(p) = &mut self.practice {
                    p.loaded = None;
                    Self::ask_cards(cx);
                }
            }
            Msg::Cards(answer) => {
                #[derive(Deserialize)]
                struct Cards {
                    cards: Vec<CardRow>,
                }
                let Some(p) = &mut self.practice else { return };
                let unauthorized = answer.status == 401;
                p.loaded = Some(match answer.found::<Cards>() {
                    Some(found) => {
                        p.rows = found.cards;
                        Ok(())
                    }
                    None => Err(unauthorized),
                });
            }
            Msg::Saved(attempt, answer) => {
                let outcome = self.outcome(answer, shared);
                self.with(shared, cx, |a, c| a.answered(attempt, outcome, c));
            }
            Msg::StartInput => {
                Command::Wake.send(cx);
                Command::Use(self.input.source()).send(cx);
            }
            msg => self.with(shared, cx, |a, c| a.update(msg, c)),
        }
    }

    fn settle(&mut self, shared: &Shared, cx: &mut Cx<App>) {
        self.input = shared.learner.profile().map_or(Input::Screen, |p| p.input);
        self.keys_active = shared.devices.active(Source::Keys);
        self.deal(shared, cx);
        self.echo(shared, cx);
    }

    fn heard(&mut self, event: &Event, shared: &mut Shared, cx: &mut Cx<App>) {
        match event {
            Event::Note(note) => {
                let note = *note;
                self.with(shared, cx, |a, c| a.note(note, c));
            }
            event => self.with(shared, cx, |a, c| a.device(event, c)),
        }
    }

    fn key(&self, key: &Key) -> Option<App> {
        if key.dialog {
            return None;
        }
        self.activity.as_ref()?.key(key, self.input, self.keys_active).map(App::Lessons)
    }

    fn view(&self, shared: &Shared) -> Html {
        match &self.practice {
            Some(p) => self.view_practice(p, shared),
            None => self.view_lesson(shared),
        }
    }
}
