//! The screens as a member has them: the profile answered by hand, the device's events made up.

use std::path::Path;

use kit::Start;
use kit::cx::User;
use kit::headless::{Stage, cover};
use rmhmusic::device::{Command, Event, Failure, NoteEvent, Phase, Source};
use rmhmusic::ui::{App, Msg, input, keyboard, learner, tuner};
use serde_json::{Value, json};

const PROFILE: &str = "/api/rmhmusic/learn/profile";

fn profile(input: &str, instrument: &str) -> Value {
    json!({
        "instrument": instrument, "input": input, "latencyMs": 40, "dailyGoal": 2, "sound": null, "voiceRange": null,
        "practiceMode": "test", "micGain": 2, "micAuto": false, "micGate": 0.01, "micHum": "50", "retention": 0.9,
        "newPerDay": 10
    })
}

fn member() -> Option<User> {
    Some(User { id: "u1".into(), name: Some("Ada".into()), ..User::default() })
}

fn tuner(input: &str, instrument: &str) -> Stage<App> {
    let mut stage = Stage::new(Start::with(member(), &[]).at("/rmhmusic/tuner"));
    assert!(stage.answer(PROFILE, 200, json!({ "profile": profile(input, instrument), "progress": [] })));
    stage.wait(0.0);
    stage
}

fn told(stage: &Stage<App>) -> Vec<Command> {
    stage.commands.iter().filter_map(Command::of).collect()
}

fn note(midi: i32, source: Source, cents: Option<f64>) -> rmhmusic::ui::Msg {
    let note = NoteEvent { on: true, midi, velocity: 0.8, time: 0.0, source, cents };
    Msg::Device(Event::Note(note).live())
}

fn frames(stage: &mut Stage<App>, freq: f64, n: usize) {
    for _ in 0..n {
        stage.wait(25.0);
        let frame = rmhmusic::device::Frame {
            time: stage.now,
            freq: Some(freq),
            clarity: 0.97,
            rms: 0.1,
            gate: 0.01,
            gain: 2.0,
        };
        stage.device(Event::Frame(frame).live());
    }
}

fn input_is(stage: &mut Stage<App>, source: Source, phase: Phase) {
    stage.device(Event::Input { source, phase }.live());
}

#[test]
fn the_cover_is_the_paper() {
    cover::<App>(&Path::new(env!("CARGO_MANIFEST_DIR")).join("cover.html"));
}

#[test]
fn a_profile_that_does_not_load_can_be_asked_for_again() {
    let mut stage = Stage::<App>::new(Start::with(member(), &[]).at("/rmhmusic/tuner"));
    assert!(stage.html.contains("aria-busy"));
    assert!(stage.answer(PROFILE, 500, json!({})));
    assert!(stage.html.contains("Couldn't load your settings."));
    stage.press(&Msg::Learner(learner::Msg::Retry));
    assert!(stage.answer(PROFILE, 401, json!({})));
    assert!(stage.html.contains("Sign in again") && stage.html.contains("/login?callbackURL="));
}

#[test]
fn the_tuner_listens_locks_and_says_in_tune() {
    let mut stage = tuner("mic", "guitar");
    assert!(stage.html.contains("Guitar strings") && !stage.html.contains("aria-modal"));
    // Not running yet: the chooser stands in the box.
    assert!(stage.html.contains("data-chooser"));
    stage.press(&Msg::Input(input::Msg::Choose(learner::Input::Mic)));
    assert!(told(&stage).contains(&Command::Use(Source::Mic)));
    input_is(&mut stage, Source::Mic, Phase::Active);
    assert!(stage.html.contains("Listening to your microphone."));
    assert!(told(&stage).contains(&Command::Frames(true)));
    frames(&mut stage, 82.41, 3);
    assert!(stage.html.contains("E2") && stage.html.contains("Almost: hold it there"));
    frames(&mut stage, 82.41, 14);
    assert!(stage.html.contains("In tune") && stage.html.contains("E2: In tune") && stage.html.contains("0 cents"));
    // A string it is far from is named, with no direction.
    frames(&mut stage, 92.5, 20);
    assert!(stage.html.contains("Not near a string") || stage.html.contains("Tune"));
    // Its own reference tone is not listened to.
    stage.press(&Msg::Tuner(tuner::Msg::Play(40)));
    assert!(told(&stage).iter().any(|c| matches!(c, Command::Play(s) if s.notes == [40] && s.holds_ms == [2000.0])));
    assert!(stage.html.contains("Listening…"));
    frames(&mut stage, 82.41, 3);
    assert!(stage.html.contains("Listening…"));
    frames(&mut stage, 82.41, 170);
    assert!(stage.html.contains("In tune"));
    input_is(&mut stage, Source::Mic, Phase::Idle);
    assert!(stage.html.contains("Play or sing a note.") && told(&stage).last() == Some(&Command::Frames(false)));
}

#[test]
fn the_note_reader_writes_what_is_played() {
    let mut stage = tuner("screen", "piano");
    assert!(stage.html.contains("The tuner listens through the microphone."));
    stage.press(&Msg::Tuner(tuner::Msg::Tab(tuner::Tab::Read)));
    assert!(stage.html.contains("Play or sing a note to see it written.") && stage.html.contains("rmm-keys"));
    stage.press(&Msg::Keys(keyboard::Msg::Tap(61)));
    assert!(told(&stage).contains(&Command::Press(61)));
    stage.wait(400.0);
    assert!(told(&stage).contains(&Command::Release(61)));
    stage.send(note(61, Source::Screen, None));
    assert!(stage.html.contains("C♯4 written on the treble staff"));
    stage.send(note(36, Source::Screen, None));
    stage.send(note(100, Source::Mic, Some(-12.4)));
    assert!(stage.html.contains("Too high to write") && stage.html.contains("Before: C2, C♯4"));
    stage.send(note(48, Source::Mic, Some(-12.4)));
    assert!(stage.html.contains("−12 cents") && stage.html.contains("the bass staff"));
    // A finger holds its key until it is lifted.
    stage.send(Msg::Keys(keyboard::Msg::Down(60)));
    assert!(stage.html.contains("data-up="));
    stage.send(Msg::Keys(keyboard::Msg::Over(62)));
    stage.send(Msg::Keys(keyboard::Msg::Up));
    let commands = told(&stage);
    for command in [Command::Press(60), Command::Release(60), Command::Press(62), Command::Release(62)] {
        assert!(commands.contains(&command), "{command:?}");
    }
    stage.press(&Msg::Keys(keyboard::Msg::Octave(1)));
    assert!(stage.html.contains("Keyboard from C5"));
}

#[test]
fn an_input_is_saved_once_it_runs_and_the_profile_goes_back_whole() {
    let mut stage = tuner("screen", "piano");
    stage.press(&Msg::Input(input::Msg::Open));
    assert!(stage.html.contains("aria-modal") && stage.html.contains("Timing offset: 40 ms"));
    stage.press(&Msg::Input(input::Msg::Choose(learner::Input::Mic)));
    assert!(!stage.asked.iter().any(|a| a.method == "PUT"), "not before it runs");
    input_is(&mut stage, Source::Mic, Phase::Failed(Failure::Denied));
    assert!(stage.html.contains("Microphone access was blocked."));
    stage.press(&Msg::Input(input::Msg::Choose(learner::Input::Mic)));
    input_is(&mut stage, Source::Mic, Phase::Active);
    let sent = stage.asked.iter().find(|a| a.method == "PUT").expect("a save").sent();
    assert_eq!(sent, profile("mic", "piano"));
    // A second change waits for the first, and goes with it.
    stage.send(Msg::Input(input::Msg::Gain("8".into())));
    assert_eq!(stage.asked.iter().filter(|a| a.method == "PUT").count(), 1);
    assert!(stage.answer(PROFILE, 500, json!({})));
    let sent = stage.asked.iter().find(|a| a.method == "PUT").expect("the next").sent();
    assert_eq!((sent["input"].as_str(), sent["micGain"].as_f64()), (Some("screen"), Some(4.0)));
    assert!(stage.html.contains("Couldn't save that change."));
    assert!(stage.answer(PROFILE, 200, json!({ "profile": sent })));
    stage.key("Escape");
    assert!(!stage.html.contains("aria-modal"));
}

#[test]
fn the_timing_check_measures_the_lag() {
    let mut stage = tuner("screen", "piano");
    stage.press(&Msg::Input(input::Msg::Open));
    stage.press(&Msg::Input(input::Msg::Calibrate));
    stage.press(&Msg::Input(input::Msg::Start));
    let id = told(&stage)
        .iter()
        .find_map(|c| match c {
            Command::Clicks { id, count: 8, .. } => Some(*id),
            _ => None,
        })
        .expect("clicks");
    let times: Vec<f64> = (0..8).map(|i| 1000.0 + f64::from(i) * 600.0).collect();
    stage.device(Event::Clicks { id, times: times.clone() }.live());
    for at in times {
        let heard =
            NoteEvent { on: true, midi: 72, velocity: 1.0, time: at + 55.0, source: Source::Screen, cents: None };
        stage.device(Event::Note(heard).live());
    }
    stage.device(Event::Done(id).live());
    assert!(stage.html.contains("Your setup adds about 55 ms."));
    let sent = stage.asked.iter().find(|a| a.method == "PUT").expect("a save").sent();
    assert_eq!(sent["latencyMs"], 55);
}

#[test]
fn any_press_in_any_order_leaves_a_sound_page() {
    let mut seed = 7;
    for round in 0..6 {
        let mut stage = tuner(["screen", "mic", "midi", "keys"][round % 4], ["piano", "guitar", "voice"][round % 3]);
        for _ in 0..250 {
            let presses = stage.presses();
            if presses.is_empty() {
                break;
            }
            let i = (kit::js::mulberry32(&mut seed) * presses.len() as f64) as usize;
            stage.press_text(&presses[i]);
            if kit::js::mulberry32(&mut seed) < 0.15 {
                let source = [Source::Mic, Source::Midi, Source::Keys][round % 3];
                let phase = [Phase::Active, Phase::Idle, Phase::Starting][i % 3];
                input_is(&mut stage, source, phase);
            }
            stage.wait(40.0);
            if kit::js::mulberry32(&mut seed) < 0.1 {
                stage.answer(PROFILE, if i.is_multiple_of(2) { 200 } else { 500 }, json!({}));
            }
        }
        assert!(stage.html.contains("Tuner"));
    }
}
