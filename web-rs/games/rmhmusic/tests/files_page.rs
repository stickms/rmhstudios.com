//! Import and transcribe as a member has them: the library script's answers made up by hand, and what is sent held to
//! the endpoints' bodies.

use kit::Start;
use kit::cx::User;
use kit::headless::Stage;
use rmhmusic::device::files::{Ask, Heard, Stage as Run};
use rmhmusic::ui::social::{report, result as result_page};
use rmhmusic::ui::songs::{import, transcribe};
use rmhmusic::ui::{App, Msg};
use serde_json::{Value, json};

const PROFILE: &str = "/api/rmhmusic/learn/profile";
const IMPORT: &str = "/api/rmhmusic/songbook/import";
const BOOK: &str = "/api/rmhmusic/songbook";

fn open(path: &str) -> Stage<App> {
    let user = Some(User { id: "u1".into(), name: Some("Ada".into()), ..User::default() });
    let mut stage = Stage::new(Start::with(user, &[]).at(path));
    let profile = json!({
        "instrument": "piano", "input": "screen", "latencyMs": 0, "dailyGoal": 1, "sound": null, "voiceRange": null
    });
    assert!(stage.answer(PROFILE, 200, json!({ "profile": profile, "progress": [] })));
    stage.wait(0.0);
    stage
}

fn asked(stage: &Stage<App>) -> Vec<Ask> {
    stage.commands.iter().filter_map(Ask::of).collect()
}

fn says(stage: &mut Stage<App>, heard: Heard) {
    stage.device(heard.live());
}

fn sent(stage: &Stage<App>, method: &str, path: &str) -> Vec<Value> {
    stage.asked.iter().filter(|a| a.method == method && a.path == path).map(|a| a.sent()).collect()
}

fn doc(letter: &str) -> Value {
    json!({
        "v": 1,
        "meta": { "fifths": 0, "beats": 4, "beatType": 4, "bpm": 90, "pickup": 0, "tuning": [40, 45, 50, 55, 59, 64],
                  "capo": 0, "clef": "treble", "display": "both" },
        "measures": [{ "events": [
            { "kind": "note", "heads": [{ "pitch": { "letter": letter, "alter": 0, "octave": 4 } }], "dur": "w", "dots": 0 }
        ] }]
    })
}

fn quota(left: Value) -> Value {
    json!({ "used": 1, "limit": 5, "left": left })
}

#[test]
fn pages_are_read_corrected_approved_and_saved_as_one_song() {
    let mut stage = open("/rmhmusic/songs/import");
    assert!(stage.html.contains("Import sheet music") && !stage.html.contains("pages left"));
    assert!(stage.answer(IMPORT, 200, quota(json!(4))));
    assert!(stage.html.contains("4 of 5 pages left this month."), "{}", stage.html);

    stage.send(Msg::Import(import::Msg::File));
    assert_eq!(asked(&stage), [Ask::Sheet { job: 1, field: "#rmm-import-file".into() }]);
    says(&mut stage, Heard::SheetOpened { job: 1, count: 2 });
    assert!(stage.html.contains("Page 1") && stage.html.contains("Page 2"));

    stage.press(&Msg::Import(import::Msg::Read { index: 0, again: false }));
    assert!(stage.html.contains("Reading the page…"));
    assert_eq!(asked(&stage).last(), Some(&Ask::Page { job: 1, index: 0 }));
    let image = |index| Heard::PageImage {
        job: 1,
        index,
        strips: vec!["data:image/jpeg;base64,AA==".into()],
        preview: "data:image/jpeg;base64,BB==".into(),
    };
    says(&mut stage, image(0));
    assert_eq!(
        sent(&stage, "POST", IMPORT),
        [json!({ "strips": ["data:image/jpeg;base64,AA=="], "instrument": "guitar" })]
    );
    assert!(stage.answer(IMPORT, 200, json!({ "doc": doc("C"), "warnings": ["A smudge"], "quota": quota(json!(3)) })));
    assert!(stage.html.contains("A smudge") && stage.html.contains("3 of 5 pages left"), "{}", stage.html);

    // A correction goes with the note and the last result, from the picture already made.
    stage.send(Msg::Import(import::Msg::Note(0, "  this is tab ".into())));
    stage.press(&Msg::Import(import::Msg::Read { index: 0, again: true }));
    let body = sent(&stage, "POST", IMPORT).remove(0);
    assert_eq!(body["note"], "this is tab");
    assert_eq!(body["previous"]["measures"], doc("C")["measures"]);
    assert_eq!(asked(&stage).len(), 2);
    assert!(stage.answer(IMPORT, 200, json!({ "doc": doc("D"), "warnings": [], "quota": quota(json!(2)) })));

    stage.press(&Msg::Import(import::Msg::Approve(0)));
    assert!(
        stage.html.contains("Approved (undo)") && stage.html.contains("Save the approved page and open the editor")
    );
    stage.press(&Msg::Import(import::Msg::Save));
    assert!(stage.html.contains("Give the song a title."));

    stage.press(&Msg::Import(import::Msg::Read { index: 1, again: false }));
    says(&mut stage, image(1));
    assert!(stage.answer(IMPORT, 200, json!({ "doc": doc("E"), "warnings": [], "quota": quota(json!(0)) })));
    assert!(stage.html.contains("You&#39;ve used") || stage.html.contains("month's pages"), "{}", stage.html);
    stage.press(&Msg::Import(import::Msg::Approve(1)));
    assert!(stage.html.contains("Save 2 approved pages and open the editor"));

    stage.send(Msg::Import(import::Msg::Title(" Two pages ".into())));
    stage.press(&Msg::Import(import::Msg::Save));
    let body = sent(&stage, "POST", BOOK).remove(0);
    assert_eq!((&body["title"], &body["composer"], &body["tags"]), (&json!("Two pages"), &json!(""), &json!([])));
    assert_eq!((&body["instrument"], &body["source"]), (&json!("guitar"), &json!("image")));
    assert_eq!(body["score"]["measures"], json!([doc("D")["measures"][0], doc("E")["measures"][0]]));
    assert!(stage.answer(BOOK, 200, json!({ "id": "s9" })));
    assert_eq!(stage.gone.as_deref(), Some("/rmhmusic/songs/s9/edit"));
}

#[test]
fn a_page_that_fails_says_why_and_an_old_files_answers_are_dropped() {
    let mut stage = open("/rmhmusic/songs/import");
    assert!(stage.answer(IMPORT, 200, quota(json!(4))));
    stage.send(Msg::Import(import::Msg::File));
    says(&mut stage, Heard::SheetFailed { job: 1, message: Some("That file is over 25 MB.".into()) });
    assert!(stage.html.contains("That file is over 25 MB."));
    stage.send(Msg::Import(import::Msg::File));
    assert!(!stage.html.contains("over 25 MB"));
    says(&mut stage, Heard::SheetOpened { job: 1, count: 9 });
    assert!(!stage.html.contains("Page 1"));
    says(&mut stage, Heard::SheetOpened { job: 2, count: 1 });

    let read = Msg::Import(import::Msg::Read { index: 0, again: false });
    stage.press(&read);
    says(&mut stage, Heard::PageFailed { job: 2, index: 0, file: true });
    assert!(stage.html.contains("be prepared"), "{}", stage.html);
    // The quota is asked again after a failure.
    assert!(stage.answer(IMPORT, 200, quota(json!(4))));
    stage.press(&read);
    let strips = vec!["data:image/png;base64,AA==".into()];
    says(&mut stage, Heard::PageImage { job: 2, index: 0, strips, preview: String::new() });
    assert!(stage.answer(IMPORT, 402, json!({})));
    assert!(stage.html.contains("month&#39;s pages") || stage.html.contains("month's pages"), "{}", stage.html);
    assert_eq!(stage.asked.iter().filter(|a| a.path == IMPORT && a.method == "GET").count(), 1);
    assert!(stage.answer(IMPORT, 200, quota(json!(4))));
    stage.press(&read);
    assert!(stage.answer(IMPORT, 500, json!({})));
    assert!(stage.html.contains("read that page"), "{}", stage.html);
}

#[test]
fn a_recording_is_transcribed_drafted_and_saved() {
    let mut stage = open("/rmhmusic/songs/transcribe");
    assert_eq!(asked(&stage), [Ask::Demucs]);
    assert!(!stage.html.contains("Find the notes<"));
    stage.send(Msg::Transcribe(transcribe::Msg::File));
    assert!(stage.html.contains("Opening the file…"));
    says(&mut stage, Heard::AudioOpened { job: 1, duration: 40.5 });
    assert!(stage.html.contains("max=\"35\"") && !stage.html.contains("Listen to"), "{}", stage.html);
    says(&mut stage, Heard::Demucs { available: true });
    assert!(stage.html.contains("Listen to"));

    stage.send(Msg::Transcribe(transcribe::Msg::Start("99".into())));
    stage.send(Msg::Transcribe(transcribe::Msg::Length("60".into())));
    stage.send(Msg::Transcribe(transcribe::Msg::Source("bass".into())));
    stage.press(&Msg::Transcribe(transcribe::Msg::Run));
    let notes = Ask::Notes { job: 2, start: 35.0, length: 60, stem: Some("bass".into()) };
    assert_eq!(asked(&stage).last(), Some(&notes));
    says(&mut stage, Heard::Stage { job: 2, stage: Run::Separate });
    says(&mut stage, Heard::Progress { job: 2, fraction: 0.5 });
    assert!(stage.html.contains("Separating the instruments…") && stage.html.contains("value=\"0.5\""));
    stage.press(&Msg::Transcribe(transcribe::Msg::Cancel));
    assert_eq!(asked(&stage).last(), Some(&Ask::Cancel));
    says(&mut stage, Heard::Stopped { job: 2, cancelled: true, separating: true });
    assert!(!stage.html.contains("Cancel<"));

    stage.press(&Msg::Transcribe(transcribe::Msg::Run));
    says(&mut stage, Heard::Stopped { job: 3, cancelled: false, separating: true });
    assert!(stage.html.contains("separate the instruments"), "{}", stage.html);
    stage.press(&Msg::Transcribe(transcribe::Msg::Run));
    says(&mut stage, Heard::Found { job: 4, count: 7 });
    let draft = |bpm| Ask::Draft { bpm, beats: 4, instrument: rmhmusic::engine::songs::library::Instrument::Guitar };
    assert_eq!(asked(&stage).last(), Some(&draft(None)));
    let drafted = |bpm, heard| Heard::Drafted { doc: serde_json::from_value(doc("C")).unwrap(), bpm, heard };
    says(&mut stage, drafted(96.0, Some(96.0)));
    assert!(stage.html.contains("Found 7 notes.") && stage.html.contains("value=\"96\""), "{}", stage.html);
    stage.send(Msg::Transcribe(transcribe::Msg::Tempo("12".into())));
    assert_eq!(asked(&stage).last(), Some(&draft(Some(40.0))));
    assert!(stage.html.contains("Use 96 bpm") && stage.html.contains("sounds like 96 bpm"));
    stage.press(&Msg::Transcribe(transcribe::Msg::HeardTempo));
    assert_eq!(asked(&stage).last(), Some(&draft(None)));

    stage.send(Msg::Transcribe(transcribe::Msg::Title("Take".into())));
    stage.press(&Msg::Transcribe(transcribe::Msg::Save));
    let body = sent(&stage, "POST", BOOK).remove(0);
    assert_eq!(
        (&body["title"], &body["source"], &body["instrument"]),
        (&json!("Take"), &json!("audio"), &json!("guitar"))
    );
    assert_eq!(body["score"]["measures"], doc("C")["measures"]);
    assert!(stage.answer(BOOK, 500, json!({})));
    assert!(stage.html.contains("make the song. Try again."));

    stage.send(Msg::Transcribe(transcribe::Msg::File));
    says(&mut stage, Heard::AudioFailed { job: 2, message: None });
    assert!(stage.html.contains("open that file."), "{}", stage.html);
}

const RESULT: &str = "/api/rmhmusic/r/AbCdEfGhIjKlMnOpQrSt_-";

fn shared(user: Option<User>) -> Stage<App> {
    Stage::new(Start::with(user, &[]).at("/rmhmusic/r/AbCdEfGhIjKlMnOpQrSt_-"))
}

fn result(name: Value, mine: bool) -> Value {
    json!({
        "state": "live", "id": "sh1", "mine": mine, "name": name, "image": null, "today": true,
        "payload": { "v": 1, "kind": "daily", "date": "2026-12-31", "score": 90, "stars": 2, "right": 18, "played": 20,
                     "skipped": 0, "avgMs": 1500 },
        "lines": { "lead": "x", "title": "x", "subtitle": "x", "stars": "x" }
    })
}

#[test]
fn a_shared_result_is_anybodys_and_says_one_thing_when_it_is_gone() {
    let mut stage = shared(None);
    assert!(stage.html.contains("Loading this result…"));
    // Nothing of a learner's is asked for.
    assert_eq!(stage.asked.iter().map(|a| a.path.as_str()).collect::<Vec<_>>(), [RESULT]);
    assert!(stage.commands.is_empty());
    assert!(stage.answer(RESULT, 429, json!({})));
    assert!(stage.html.contains("load this result."), "{}", stage.html);
    stage.press(&Msg::Result(result_page::Msg::Retry));
    assert!(stage.answer(RESULT, 200, json!({ "state": "gone" })));
    assert!(stage.html.contains("This result is no longer shared") && stage.html.contains("Try RMH Music"));

    let mut stage = shared(None);
    assert!(stage.answer(RESULT, 200, result(Value::Null, false)));
    assert!(stage.html.contains("90 points") && stage.html.contains("18 of 20 right"), "{}", stage.html);
    assert!(stage.html.contains("A learner") && !stage.html.contains("data-slot=\"avatar\""));
    assert!(!stage.html.contains("Report") && !stage.html.contains("challenge"));
}

#[test]
fn a_signed_in_viewer_may_report_another_members_result() {
    let user = User { id: "u2".into(), ..User::default() };
    let mut stage = shared(Some(user.clone()));
    assert!(stage.answer(RESULT, 200, result(json!("Ada"), false)));
    assert!(stage.html.contains("Ada") && stage.html.contains("data-slot=\"avatar\""));
    assert!(stage.html.contains("challenge"));
    stage.press(&Msg::Result(result_page::Msg::Report));
    stage.key("Escape");
    assert!(!stage.html.contains("aria-modal"));
    stage.press(&Msg::Result(result_page::Msg::Report));
    stage.send(Msg::Result(result_page::Msg::Reported(report::Msg::Reason(0))));
    stage.press_text(&kit::act(&Msg::Result(result_page::Msg::Reported(report::Msg::Submit))));
    assert_eq!(
        sent(&stage, "POST", "/api/moderation/report"),
        [json!({ "entityType": "music-share", "entityId": "sh1", "reason": "SPAM" })]
    );

    let mut stage = shared(Some(user));
    assert!(stage.answer(RESULT, 200, result(json!("Ada"), true)));
    assert!(!stage.html.contains("Report"));
}
