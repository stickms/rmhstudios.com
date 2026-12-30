//! The songbook and the song's page as a member has them: the answers made up by hand, and what is sent held to the
//! endpoints' bodies.

use kit::Start;
use kit::cx::User;
use kit::headless::Stage;
use rmhmusic::device::{Command, Event, NoteEvent, Source};
use rmhmusic::engine::score::editor::Action;
use rmhmusic::engine::songs::scoring::Mode;
use rmhmusic::ui::songs::{editor, library, new, play};
use rmhmusic::ui::{App, Msg};
use serde_json::{Value, json};

const PROFILE: &str = "/api/rmhmusic/learn/profile";
const BOOK: &str = "/api/rmhmusic/songbook";
const FOLDERS: &str = "/api/rmhmusic/folders";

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

fn summary(id: &str, title: &str, visibility: &str) -> Value {
    json!({
        "id": id, "title": title, "composer": "Ada", "instrument": "piano", "tags": ["a"], "visibility": visibility,
        "hidden": false, "source": "editor", "bytes": 1, "mine": true, "updatedAt": "2026-01-01T00:00:00.000Z"
    })
}

fn sent(stage: &Stage<App>, method: &str, path: &str) -> Vec<Value> {
    stage.asked.iter().filter(|a| a.method == method && a.path == path).map(|a| a.sent()).collect()
}

#[test]
fn the_library_shows_folders_and_songs_and_changes_them_with_the_same_bodies() {
    let mut stage = open("/rmhmusic/songs");
    assert!(stage.answer(
        "/api/rmhmusic/songs",
        200,
        json!({ "bests": [{ "songId": "s1", "mode": "wait", "bestScore": 80 }] })
    ));
    assert!(stage.answer(
        FOLDERS,
        200,
        json!({ "folders": [{ "id": "f1", "name": "Old", "parentId": null, "songCount": 0 }] })
    ));
    assert!(stage.answer(BOOK, 200, json!({ "songs": [summary("s1", "One", "private")], "nextCursor": "c1" })));
    assert!(stage.html.contains("Wait for me: best 80."), "{}", stage.html);
    stage.press(&Msg::Songs(library::Msg::More));
    assert!(stage.answer(
        "/api/rmhmusic/songbook?cursor=c1",
        200,
        json!({ "songs": [summary("s2", "Two", "public")], "nextCursor": null })
    ));
    assert!(stage.html.contains("One") && stage.html.contains("Two") && !stage.html.contains("Show more"));

    // A new folder.
    stage.press(&Msg::Songs(library::Msg::NewFolder));
    stage.press(&Msg::Songs(library::Msg::Confirm));
    assert!(stage.html.contains("Give the folder a name."));
    stage.send(Msg::Songs(library::Msg::Name(" Mine ".into())));
    stage.press(&Msg::Songs(library::Msg::Confirm));
    assert_eq!(sent(&stage, "POST", FOLDERS), [json!({ "name": "Mine", "parentId": null })]);
    assert!(stage.answer(FOLDERS, 200, json!({})));

    // Public needs the word that it may be shared.
    stage.press(&Msg::Songs(library::Msg::Visibility(0)));
    assert!(sent(&stage, "PATCH", "/api/rmhmusic/songbook/s1").is_empty());
    stage.press(&Msg::Songs(library::Msg::Confirm));
    assert_eq!(
        sent(&stage, "PATCH", "/api/rmhmusic/songbook/s1"),
        [json!({ "visibility": "public", "attested": true })]
    );
    assert!(stage.answer("/api/rmhmusic/songbook/s1", 500, json!({})));
    assert!(stage.html.contains("Couldn&#39;t make the song public.") || stage.html.contains("make the song public."));
    stage.press(&Msg::Songs(library::Msg::Visibility(1)));
    assert_eq!(sent(&stage, "PATCH", "/api/rmhmusic/songbook/s2"), [json!({ "visibility": "private" })]);

    assert!(stage.answer("/api/rmhmusic/songbook/s2", 500, json!({})));
    stage.press(&Msg::Songs(library::Msg::Delete(0)));
    stage.key("Escape");
    assert!(!stage.html.contains("aria-modal"), "Escape closes the question");
    assert!(sent(&stage, "DELETE", "/api/rmhmusic/songbook/s1").is_empty());
    stage.press(&Msg::Songs(library::Msg::Delete(0)));
    stage.press(&Msg::Songs(library::Msg::Confirm));
    assert_eq!(sent(&stage, "DELETE", "/api/rmhmusic/songbook/s1").len(), 1);
    assert!(stage.answer("/api/rmhmusic/songbook/s1", 500, json!({})));

    stage.send(Msg::Songs(library::Msg::Add(0, "f1".into())));
    assert!(stage.asked.iter().any(|a| a.method == "PUT" && a.path == "/api/rmhmusic/folders/f1/songs/s1"));

    // Searching waits for the last key.
    stage.press(&Msg::Songs(library::Msg::Tab(library::Tab::Public)));
    stage.send(Msg::Songs(library::Msg::Typed(" ode ".into())));
    stage.wait(100.0);
    stage.send(Msg::Songs(library::Msg::Typed(" ode to ".into())));
    stage.wait(300.0);
    assert!(stage.asked.iter().any(|a| a.path == "/api/rmhmusic/songbook/search?q=ode+to"));
    assert!(!stage.asked.iter().any(|a| a.path == "/api/rmhmusic/songbook/search?q=ode"));
}

fn head(letter: &str, octave: i32) -> Value {
    json!({ "pitch": { "letter": letter, "alter": 0, "octave": octave } })
}

/// Two bars: C D E F, then a half G and a half rest.
fn song(mine: bool) -> Value {
    let note = |letter: &str, dur: &str| json!({ "kind": "note", "heads": [head(letter, 4)], "dur": dur, "dots": 0 });
    let score = json!({
        "v": 1,
        "meta": { "fifths": 0, "beats": 4, "beatType": 4, "bpm": 60, "pickup": 0, "tuning": [40, 45, 50, 55, 59, 64],
                  "capo": 0, "clef": "treble", "display": "both" },
        "measures": [
            { "events": [note("C", "q"), note("D", "8"), note("D", "8"), note("E", "q"), note("F", "q")] },
            { "events": [note("G", "h"), { "kind": "rest", "dur": "h", "dots": 0 }] }
        ]
    });
    let mut song = summary("s1", "Scale", "public");
    song["mine"] = json!(mine);
    song["score"] = score;
    song
}

const NOTES: [i32; 6] = [60, 62, 62, 64, 65, 67];

fn open_song(mine: bool) -> Stage<App> {
    let mut stage = open("/rmhmusic/songs/s1");
    assert!(stage.answer("/api/rmhmusic/songbook/s1", 200, song(mine)));
    assert!(stage.answer("/api/rmhmusic/songs", 200, json!({ "bests": [] })));
    stage.wait(0.0);
    stage
}

fn play_note(stage: &mut Stage<App>, midi: i32) {
    for on in [true, false] {
        let note = NoteEvent { on, midi, velocity: 0.8, time: stage.now, source: Source::Screen, cents: None };
        stage.send(Msg::Device(Event::Note(note).live()));
    }
}

#[test]
fn wait_for_me_is_played_to_the_end_saved_and_drilled_without_saving() {
    let mut stage = open_song(false);
    assert!(stage.html.contains("No best yet."), "{}", stage.html);
    assert!(stage.html.contains("Written music") && stage.html.contains("Report"));
    stage.press(&Msg::Song(play::Msg::Start));
    assert!(stage.html.contains("Play C."), "{}", stage.html);
    stage.wait(100.0);
    play_note(&mut stage, 61);
    assert!(stage.html.contains("That was C♯. Play C."), "{}", stage.html);
    play_note(&mut stage, 61);
    for midi in NOTES {
        stage.wait(1000.0);
        play_note(&mut stage, midi);
    }
    let body = sent(&stage, "POST", "/api/rmhmusic/songs/best").remove(0);
    assert_eq!(body["songId"], "s1");
    assert_eq!(body["run"], json!({ "mode": "wait", "wrong": [2, 0, 0, 0, 0, 0] }));
    assert_eq!(body["durationMs"].as_f64(), Some(6100.0), "{body}");
    assert!(stage.html.contains("Right first time: 5 of 6 notes."), "{}", stage.html);
    let best = json!({ "outcome": "saved", "best": { "songId": "s1", "mode": "wait", "bestScore": 90, "score": 83 } });
    assert!(stage.answer("/api/rmhmusic/songs/best", 200, best));
    assert!(stage.html.contains("Saved. Score 83, your best 90."), "{}", stage.html);
    assert!(stage.html.contains("Share best") && stage.html.contains("Practice these bars"));

    stage.press(&Msg::Song(play::Msg::SpotOpen));
    assert!(stage.html.contains("Practising Bar 1 (1 of 1)"), "{}", stage.html);
    stage.press(&Msg::Song(play::Msg::Start));
    for midi in &NOTES[..5] {
        stage.wait(300.0);
        play_note(&mut stage, *midi);
    }
    stage.wait(0.0);
    assert!(stage.html.contains("Clean pass. These bars are solid."), "{}", stage.html);
    assert!(sent(&stage, "POST", "/api/rmhmusic/songs/best").is_empty(), "a spot run is never saved");
    stage.press(&Msg::Song(play::Msg::SpotExit));
    assert!(stage.html.contains("Wait for me"));
}

#[test]
fn play_along_counts_in_and_scores_by_time() {
    let mut stage = open_song(true);
    assert!(stage.html.contains("Edit score"));
    stage.press(&Msg::Song(play::Msg::Mode(Mode::Play)));
    stage.press(&Msg::Song(play::Msg::Start));
    assert!(stage.html.contains("Listen to the count."));
    let (id, bpm, count) = stage
        .commands
        .iter()
        .filter_map(Command::of)
        .find_map(|c| match c {
            Command::Metronome { id, bpm, count, .. } => Some((id, bpm, count)),
            _ => None,
        })
        .expect("the metronome");
    assert_eq!((bpm, count), (60.0, Some(4 + 6)));
    let at = stage.now + 100.0;
    stage.send(Msg::Device(Event::Beat { id, beat: 0, bar: 0, at }.live()));
    // Each note on its beat: onsets 0, 1, 1.5, 2, 3, 4.
    let t0 = at + 4000.0;
    for (midi, onset) in NOTES.into_iter().zip([0.0, 1.0, 1.5, 2.0, 3.0, 4.0]) {
        stage.wait(t0 + onset * 1000.0 - stage.now);
        play_note(&mut stage, midi);
    }
    stage.wait(3000.0);
    let body = sent(&stage, "POST", "/api/rmhmusic/songs/best").remove(0);
    let hit = json!({ "outcome": "right", "offMs": 0 });
    let run = &body["run"];
    assert_eq!((run["mode"].clone(), run["extras"].clone()), (json!("play"), json!(0)));
    assert_eq!(run["notes"].as_array().map(Vec::len), Some(6));
    assert_eq!(run["notes"][3]["outcome"], hit["outcome"], "{body}");
    assert!(stage.commands.iter().filter_map(Command::of).any(|c| c == Command::Cancel(id)), "the metronome stops");
    assert!(stage.answer("/api/rmhmusic/songs/best", 500, json!({})));
    assert!(stage.html.contains("Couldn't save this run."));
    stage.press(&Msg::Song(play::Msg::Retry));
    assert_eq!(sent(&stage, "POST", "/api/rmhmusic/songs/best").len(), 1);
}

#[test]
fn a_song_that_is_not_there_says_so_and_listening_plays_it() {
    let mut stage = open("/rmhmusic/songs/nope");
    assert!(stage.answer("/api/rmhmusic/songbook/nope", 404, json!({ "error": "not found" })));
    assert!(stage.html.contains("Song not found"));

    let mut stage = open_song(true);
    stage.press(&Msg::Song(play::Msg::Listen(rmhmusic::ui::songs::sheet::Msg::Toggle)));
    stage.wait(10_000.0);
    let played: Vec<i32> = stage
        .commands
        .iter()
        .filter_map(Command::of)
        .filter_map(|c| match c {
            Command::Play(s) => Some(s.notes[0]),
            _ => None,
        })
        .collect();
    assert_eq!(played, NOTES);
}

#[test]
fn the_editor_writes_saves_after_a_while_and_keeps_what_was_typed_meanwhile() {
    let mut stage = open("/rmhmusic/songs/s1/edit");
    assert!(stage.answer("/api/rmhmusic/songbook/s1", 200, song(true)));
    stage.wait(0.0);
    assert!(stage.html.contains("All changes saved."), "{}", stage.html);
    assert!(stage.html.contains("Measure 1, Quarter note C4"));
    let write = |a| Msg::Editor(editor::Msg::Do(a));
    stage.send(write(Action::MoveCursorTo { measure: 1, event: 2 }));
    stage.press(&write(Action::AddMeasure));
    stage.key("g");
    assert!(stage.html.contains("Unsaved changes."), "{}", stage.html);
    stage.wait(4900.0);
    assert!(sent(&stage, "PATCH", "/api/rmhmusic/songbook/s1").is_empty());
    stage.wait(200.0);
    let body = sent(&stage, "PATCH", "/api/rmhmusic/songbook/s1").remove(0);
    assert_eq!(body.as_object().map(|o| o.len()), Some(1));
    assert_eq!(
        body["score"]["measures"][2]["events"],
        json!([{ "kind": "note", "heads": [head("G", 4)], "dur": "q", "dots": 0 }])
    );
    assert_eq!(body["score"]["measures"][1]["events"][1], json!({ "kind": "rest", "dur": "h", "dots": 0 }));
    // An edit while it is on its way stays unsaved, and goes after it.
    stage.key("a");
    assert!(stage.answer("/api/rmhmusic/songbook/s1", 200, song(true)));
    assert!(stage.html.contains("Unsaved changes."));
    stage.wait(5100.0);
    assert_eq!(sent(&stage, "PATCH", "/api/rmhmusic/songbook/s1").len(), 1);
    assert!(stage.answer("/api/rmhmusic/songbook/s1", 500, json!({})));
    assert!(stage.html.contains("save. Your changes are still here"), "{}", stage.html);
    stage.press(&Msg::Editor(editor::Msg::SaveNow));
    assert!(stage.answer("/api/rmhmusic/songbook/s1", 200, song(true)));
    assert!(stage.html.contains("All changes saved."));
    // The settings, the tab and a chord.
    stage.send(Msg::Editor(editor::Msg::Set(editor::Setting::Bpm, "1".into())));
    assert!(stage.html.contains("All changes saved."));
    stage.send(Msg::Editor(editor::Msg::Set(editor::Setting::Bpm, "120".into())));
    stage.send(Msg::Editor(editor::Msg::Chord("Am".into())));
    stage.press(&Msg::Editor(editor::Msg::SetChord));
    stage.press(&Msg::Editor(editor::Msg::WriteFret));
    assert!(stage.html.contains("download=\"Scale.musicxml\""));
}

#[test]
fn another_members_song_is_not_edited() {
    let mut stage = open("/rmhmusic/songs/s1/edit");
    assert!(stage.answer("/api/rmhmusic/songbook/s1", 200, song(false)));
    assert!(stage.html.contains("Only the member who made a song can edit it."), "{}", stage.html);
}

#[test]
fn a_new_song_is_made_with_the_forms_body_and_opens_in_the_editor() {
    let mut stage = open("/rmhmusic/songs/new");
    stage.press(&Msg::NewSong(new::Msg::Create));
    assert!(stage.html.contains("Give the song a title."));
    stage.send(Msg::NewSong(new::Msg::Title(" Tune ".into())));
    stage.send(Msg::NewSong(new::Msg::Instrument("bass".into())));
    stage.send(Msg::NewSong(new::Msg::Tags("a, b,, c ".into())));
    stage.press(&Msg::NewSong(new::Msg::Create));
    let body = sent(&stage, "POST", BOOK).remove(0);
    let score = json!({
        "v": 1,
        "meta": { "fifths": 0, "beats": 4, "beatType": 4, "bpm": 90, "pickup": 0.0, "tuning": [28, 33, 38, 43], "capo": 0,
                  "clef": "bass", "display": "both" },
        "measures": [{ "events": [] }]
    });
    assert_eq!(body["title"], "Tune");
    assert_eq!((body["composer"].clone(), body["instrument"].clone()), (json!(""), json!("bass")));
    assert_eq!((body["tags"].clone(), body["source"].clone()), (json!(["a", "b", "c"]), json!("editor")));
    for key in ["fifths", "beats", "beatType", "bpm", "tuning", "capo", "clef", "display"] {
        assert_eq!(body["score"]["meta"][key], score["meta"][key], "{key}");
    }
    assert_eq!(body["score"]["measures"], score["measures"]);
    assert!(stage.answer(BOOK, 413, json!({})));
    assert!(stage.html.contains("reached your song limit"));
    stage.press(&Msg::NewSong(new::Msg::Create));
    assert!(stage.answer(BOOK, 201, json!({ "id": "n1" })));
    assert_eq!(stage.gone.as_deref(), Some("/rmhmusic/songs/n1/edit"));
}
