//! The lessons as a member has them: each is played to its end with any answer, and what is saved is the body the React
//! screen sends.

use kit::Start;
use kit::cx::User;
use kit::headless::Stage;
use rmhmusic::device::{Command, Event};
use rmhmusic::ui::{App, Msg, lessons};
use serde_json::{Value, json};

const PROFILE: &str = "/api/rmhmusic/learn/profile";
const COMPLETE: &str = "/api/rmhmusic/learn/lesson-complete";
const CARDS: &str = "/api/rmhmusic/learn/cards";

fn profile(instrument: &str, mode: &str) -> Value {
    json!({
        "instrument": instrument, "input": "screen", "latencyMs": 40, "dailyGoal": 2, "sound": null,
        "voiceRange": "alto", "practiceMode": mode, "micGain": 2, "micAuto": false, "micGate": 0.01, "micHum": "50",
        "retention": 0.9, "newPerDay": 10
    })
}

fn open(path: &str, instrument: &str, mode: &str) -> Stage<App> {
    let user = User { id: "u1".into(), name: Some("Ada".into()), ..User::default() };
    let mut stage = Stage::new(Start::with(Some(user), &[]).at(path));
    assert!(stage.answer(PROFILE, 200, json!({ "profile": profile(instrument, mode), "progress": [] })));
    stage.wait(0.0);
    stage
}

fn lesson(id: &str, instrument: &str, mode: &str) -> Stage<App> {
    open(&format!("/rmhmusic/lesson/{id}"), instrument, mode)
}

fn press(stage: &mut Stage<App>, msg: lessons::Msg) {
    stage.press(&Msg::Lessons(msg));
}

fn offered(stage: &Stage<App>, msg: lessons::Msg) -> bool {
    stage.presses().contains(&kit::act(&Msg::Lessons(msg)))
}

/// The device says the pattern the screen asked for has sounded.
fn hear(stage: &mut Stage<App>) {
    let id = stage.commands.iter().filter_map(Command::of).rev().find_map(|c| match c {
        Command::Pattern { id, .. } => Some(id),
        _ => None,
    });
    let played = stage.commands.iter().filter_map(Command::of).rev().find_map(|c| match c {
        Command::Play(sequence) => Some(sequence.id),
        _ => None,
    });
    if let Some(id) = id.or(played) {
        stage.device(Event::Heard(id).live());
    } else {
        stage.device(Event::Sound { status: rmhmusic::device::SoundStatus::Ready, fallback: None }.live());
    }
}

/// Answers whatever is asked until the session is saving.
fn play(stage: &mut Stage<App>) {
    for _ in 0..400 {
        if stage.asked.iter().any(|a| a.method == "POST") {
            return;
        }
        if stage.html.contains("data-next=\"\" data-do=") && !stage.html.contains("data-next=\"\" data-do=\"\"") {
            let next = stage.html.split("data-next=\"\"").nth(1).unwrap().split('>').next().unwrap();
            if !next.contains("inert") {
                press(stage, lessons::Msg::Next);
                continue;
            }
        }
        if offered(stage, lessons::Msg::Check) || stage.html.contains("aria-label=\"Root note\"") {
            press(stage, lessons::Msg::Pick(0, 2));
            press(stage, lessons::Msg::Pick(2, 0));
            if offered(stage, lessons::Msg::Pick(3, 0)) {
                press(stage, lessons::Msg::Pick(3, 0));
            }
            press(stage, lessons::Msg::Check);
        } else if offered(stage, lessons::Msg::Letter(2)) {
            press(stage, lessons::Msg::Letter(2));
        } else if offered(stage, lessons::Msg::Choice(0)) {
            press(stage, lessons::Msg::Choice(0));
        } else {
            hear(stage);
        }
    }
    panic!("the lesson never ends:\n{}", stage.html);
}

#[test]
fn every_question_lesson_is_played_to_its_save() {
    let ids = [
        "staff-what-is-a-staff",
        "staff-treble-notes",
        "staff-find-middle-c",
        "bass-clef-lines-spaces",
        "bass-clef-all",
        "grand-staff-middle",
        "staff-sharps-flats",
        "staff-sharps-flats-bass",
        "staff-keys-sharps",
        "staff-keys-flats",
        "voice-staff-notes",
        "key-signatures-major",
        "key-signatures-minor",
        "chords-read-root-position",
        "chords-read-inversions",
        "intervals-read-second-third",
        "intervals-read-fourth-fifth-octave",
        "intervals-read-all-sizes",
        "intervals-read-seconds-thirds-quality",
        "intervals-read-quality-wider",
        "rhythm-note-values",
        "rhythm-44-vs-34",
        "ear-second-third",
        "ear-fifth-octave",
        "ear-major-minor",
        "chords-ear-four-qualities",
    ];
    for id in ids {
        for mode in ["test", "learning"] {
            let instrument = if id.starts_with("voice") { "voice" } else { "piano" };
            let mut stage = lesson(id, instrument, mode);
            // In learning mode a wrong answer comes back until it is right: answered in test mode's way it would not end.
            if mode == "learning" {
                assert!(stage.html.contains("Lesson") || stage.html.contains("data-next"), "{id}: {}", stage.html);
                continue;
            }
            play(&mut stage);
            let asked = stage.asked.iter().find(|a| a.method == "POST").unwrap();
            assert_eq!(asked.path, COMPLETE, "{id}");
            let body = asked.sent();
            assert_eq!(body["lessonId"], id);
            assert!(body["stars"].as_i64().unwrap() <= 3 && body["score"].as_i64().unwrap() <= 100, "{id}: {body}");
            assert!(body["durationMs"].is_number(), "{id}: {body}");
            assert!(stage.html.contains("Saving…"), "{id}: {}", stage.html);

            // A save that fails is offered again, with the same result.
            assert!(stage.answer(COMPLETE, 500, json!({})));
            press(&mut stage, lessons::Msg::Retry);
            assert_eq!(stage.asked.iter().find(|a| a.path == COMPLETE).unwrap().sent()["score"], body["score"]);
            assert!(stage.answer(COMPLETE, 200, json!({ "progress": [] })));
            assert!(stage.html.contains("Back to your lessons"), "{id}");
            assert!(!stage.html.contains("Try again"), "{id}: {}", stage.html);
        }
    }
}

#[test]
fn a_session_that_ended_keeps_the_result_and_offers_sign_in() {
    let mut stage = lesson("rhythm-note-values", "piano", "test");
    play(&mut stage);
    assert!(stage.answer(COMPLETE, 401, json!({})));
    assert!(stage.html.contains("/login?callbackURL=/rmhmusic/lesson/rhythm-note-values"), "{}", stage.html);
}

#[test]
fn practice_posts_a_review_for_each_card_and_pays_nothing() {
    let mut stage = open("/rmhmusic/practice", "piano", "test");
    let due = json!({ "cards": [{ "cardId": "treble:64", "due": "2020-01-01T00:00:00.000Z",
        "lastReviewAt": "2019-12-31T00:00:00.000Z", "stability": 1.0, "difficulty": 5.0, "reps": 1, "lapses": 0 }] });
    assert!(stage.answer(CARDS, 200, due));
    play(&mut stage);
    let asked = stage.asked.iter().find(|a| a.method == "POST").unwrap();
    assert_eq!(asked.path, CARDS);
    let body = asked.sent();
    let reviews = body["reviews"].as_array().unwrap();
    assert!(!reviews.is_empty() && reviews[0]["cardId"] == "treble:64", "{body}");
    assert!(
        reviews.iter().all(|r| ["again", "hard", "good", "easy"].contains(&r["grade"].as_str().unwrap())),
        "{body}"
    );
    assert!(stage.answer(CARDS, 200, json!({ "cards": [] })));
    assert!(stage.html.contains("Back to your lessons"));
}

#[test]
fn a_chord_played_on_the_keys_answers_once_its_notes_are_gathered() {
    let mut stage = lesson("chord-play-c-major", "piano", "test");
    let note = |midi: i32, time: f64| {
        let note = rmhmusic::device::NoteEvent {
            on: true,
            midi,
            velocity: 0.8,
            time,
            source: rmhmusic::device::Source::Screen,
            cents: None,
        };
        Msg::Device(Event::Note(note).live())
    };
    for root in [60, 65, 67] {
        for (i, step) in [0, 4, 7].into_iter().enumerate() {
            stage.send(note(root + step, stage.now + i as f64));
        }
        stage.wait(700.0);
        press(&mut stage, lessons::Msg::Next);
        for step in [0, 4, 7] {
            let off = rmhmusic::device::NoteEvent {
                on: false,
                midi: root + step,
                velocity: 0.0,
                time: stage.now,
                source: rmhmusic::device::Source::Screen,
                cents: None,
            };
            stage.send(Msg::Device(Event::Note(off).live()));
        }
    }
    let body = stage.asked.iter().find(|a| a.path == COMPLETE).unwrap().sent();
    assert_eq!((body["score"].as_i64(), body["stars"].as_i64()), (Some(100), Some(3)), "{body}");
}

fn note(midi: i32, time: f64, source: rmhmusic::device::Source, on: bool) -> Msg {
    let note = rmhmusic::device::NoteEvent { on, midi, velocity: 0.8, time, source, cents: None };
    Msg::Device(Event::Note(note).live())
}

#[test]
fn a_pitch_match_takes_three_tries_and_scores_the_best_of_each() {
    let mut stage = lesson("match-c", "piano", "test");
    for target in 0..10 {
        // Three wrong notes end a target with nothing.
        for i in 0..3 {
            stage.wait(400.0);
            stage.send(note(30, stage.now, rmhmusic::device::Source::Midi, true));
            assert_eq!(stage.html.contains("Out of tries"), i == 2, "{target} {i}: {}", stage.html);
        }
        press(&mut stage, lessons::Msg::Next);
    }
    let body = stage.asked.iter().find(|a| a.path == COMPLETE).unwrap().sent();
    assert_eq!((body["score"].as_i64(), body["stars"].as_i64()), (Some(0), Some(0)), "{body}");
}

#[test]
fn every_pitch_match_address_draws() {
    for (id, instrument) in
        [("match-white-keys", "guitar"), ("voice-match-five", "voice"), ("voice-interval-steps", "voice")]
    {
        let stage = lesson(id, instrument, "test");
        assert!(stage.html.contains("rmm-match") && stage.html.contains("Note 1 of 10"), "{id}: {}", stage.html);
    }
}

#[test]
fn the_first_note_saves_three_stars_once() {
    let mut stage = lesson("play-first-note", "piano", "test");
    for midi in [60, 64, 67] {
        stage.send(note(midi, stage.now, rmhmusic::device::Source::Screen, true));
    }
    assert_eq!(stage.asked.iter().filter(|a| a.path == COMPLETE).count(), 1);
    let body = stage.asked[0].sent();
    assert_eq!((body["score"].as_i64(), body["stars"].as_i64()), (Some(100), Some(3)), "{body}");
    assert!(stage.html.contains("You played C4."), "{}", stage.html);
}

#[test]
fn notes_are_found_on_the_keys_and_the_fretboard() {
    // Every note played is tried against each target until it is the one.
    let mut stage = lesson("keys-layout-and-strings", "piano", "learning");
    for _ in 0..200 {
        if stage.asked.iter().any(|a| a.path == COMPLETE) {
            break;
        }
        for midi in [60, 62, 64, 65, 67, 69, 71] {
            stage.send(note(midi, stage.now, rmhmusic::device::Source::Midi, true));
            if offered(&stage, lessons::Msg::Next) && !stage.html.contains("data-next=\"\" data-do=\"\" inert") {
                stage.send(Msg::Lessons(lessons::Msg::Next));
            }
        }
    }
    assert!(stage.asked.iter().any(|a| a.path == COMPLETE), "{}", stage.html);

    let mut stage = lesson("fretboard-first-frets", "guitar", "test");
    for _ in 0..10 {
        press(&mut stage, lessons::Msg::Pick(0, 0));
        press(&mut stage, lessons::Msg::Next);
    }
    assert!(stage.asked.iter().any(|a| a.path == COMPLETE), "{}", stage.html);
}

#[test]
fn a_scale_is_answered_on_its_eighth_note() {
    let mut stage = lesson("scales-major-white", "piano", "test");
    for start in [60, 67, 62, 65] {
        for step in [0, 2, 4, 5, 7, 9, 11, 12] {
            stage.send(note(start + step, stage.now, rmhmusic::device::Source::Midi, true));
        }
        press(&mut stage, lessons::Msg::Next);
    }
    let body = stage.asked.iter().find(|a| a.path == COMPLETE).unwrap().sent();
    assert_eq!((body["score"].as_i64(), body["stars"].as_i64()), (Some(100), Some(3)), "{body}");
    let guitar = lesson("scales-major-all", "guitar", "test");
    assert!(guitar.html.contains("rmm-fret__grid"));
}

#[test]
fn a_sound_picked_on_the_home_is_saved_and_heard() {
    let mut stage = open("/rmhmusic", "piano", "test");
    stage.press(&Msg::Sound(rmhmusic::ui::sound::Msg::Open));
    assert!(stage.html.contains("aria-modal") && stage.html.contains("Nylon-string guitar"), "{}", stage.html);
    // Keyboards (piano, organ), then plucked strings: the third is the steel-string guitar.
    stage.press(&Msg::Sound(rmhmusic::ui::sound::Msg::Pick(2)));
    let put = stage.asked.iter().find(|a| a.method == "PUT" && a.path == PROFILE).unwrap().sent();
    assert_eq!(put["sound"], "guitar", "{put}");
    assert!(stage.commands.iter().filter_map(Command::of).any(|c| matches!(c, Command::Play(s) if s.notes == [55])));
    // The learner's own instrument is stored as "follow the instrument".
    assert!(stage.answer(PROFILE, 200, json!({ "profile": profile("piano", "test") })));
    stage.press(&Msg::Sound(rmhmusic::ui::sound::Msg::Pick(0)));
    let put = stage.asked.iter().find(|a| a.method == "PUT").unwrap().sent();
    assert!(put["sound"].is_null(), "{put}");
    stage.key("Escape");
    assert!(!stage.html.contains("rmm-sound-title"));
}

/// The clicks of the run the screen asked for are said to sound, `at` as the device would time them.
fn click(stage: &mut Stage<App>, per_bar: u32, count: u32, taps: impl Fn(u32, f64) -> Option<f64>) {
    let (id, bpm) = stage
        .commands
        .iter()
        .filter_map(Command::of)
        .rev()
        .find_map(|c| match c {
            Command::Metronome { id, bpm, .. } => Some((id, bpm)),
            _ => None,
        })
        .expect("no metronome was asked for");
    let start = stage.now + 100.0;
    for n in 0..count {
        let at = start + f64::from(n) * 60_000.0 / bpm;
        stage.wait((at - 50.0 - stage.now).max(0.0));
        stage.device(Event::Beat { id, beat: n % per_bar, bar: n / per_bar, at }.live());
        stage.wait((at - stage.now).max(0.0));
        if let Some(time) = taps(n, at) {
            stage.send(note(72, time, rmhmusic::device::Source::Midi, true));
        }
    }
    stage.wait(2000.0);
}

#[test]
fn tapping_every_beat_on_time_saves_three_stars() {
    let mut stage = lesson("rhythm-tap-the-beat", "piano", "test");
    stage.device(Event::Sound { status: rmhmusic::device::SoundStatus::Ready, fallback: None }.live());
    press(&mut stage, lessons::Msg::Start);
    // The profile's latency is 40 ms.
    click(&mut stage, 4, 20, |n, at| (n >= 4).then_some(at + 40.0));
    let body = stage.asked.iter().find(|a| a.path == COMPLETE).expect("no save").sent();
    assert_eq!((body["score"].as_i64(), body["stars"].as_i64()), (Some(100), Some(3)), "{body}");
    assert!(stage.html.contains("16 of 16 beats on time"), "{}", stage.html);
    // A clean run speeds the next one up.
    assert_eq!(stage.stored.get("rmh-music-tap-beat-bpm").map(String::as_str), Some("88"));
}

#[test]
fn a_rhythm_is_heard_before_it_is_tapped_and_the_lesson_saves() {
    let mut stage = lesson("rhythm-read-quarters-halves", "piano", "test");
    stage.device(Event::Sound { status: rmhmusic::device::SoundStatus::Ready, fallback: None }.live());
    for _ in 0..8 {
        press(&mut stage, lessons::Msg::Listen);
        let id = stage.commands.iter().filter_map(Command::of).rev().find_map(|c| match c {
            Command::Rhythm { id, .. } => Some(id),
            _ => None,
        });
        stage.device(Event::Heard(id.expect("no rhythm was asked for")).live());
        press(&mut stage, lessons::Msg::Begin);
        click(&mut stage, 4, 8, |_, _| None);
        press(&mut stage, lessons::Msg::Next);
    }
    let body = stage.asked.iter().find(|a| a.path == COMPLETE).expect("no save").sent();
    assert_eq!(body["score"].as_i64(), Some(0), "{body}");
}
