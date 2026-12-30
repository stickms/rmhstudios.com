//! The songs, scores and songbook rules beside the TypeScript's, case by case (`trace/songs.ts`). `SONGS_TRACE`
//! names another file, for a longer run.

use rmhmusic::engine::input::events::{NoteEvent, Source};
use rmhmusic::engine::learn::schemas::{Instrument, VoiceRange};
use rmhmusic::engine::score::editor::{self, Action, MetaPatch};
use rmhmusic::engine::score::schema::{Dur, Letter, Pitch, ScoreDoc};
use rmhmusic::engine::score::{editor_keys, layout, melody, musicxml, playback, player, ties};
use rmhmusic::engine::songs::hear_gate::{Hearing, takes_note};
use rmhmusic::engine::songs::layout::score_layout;
use rmhmusic::engine::songs::library::{FolderRow, folder_lines, search_text};
use rmhmusic::engine::songs::machine::{After, Effect, Event, Phase, State};
use rmhmusic::engine::songs::score::{Song, Version, notes_of, phrase_at, song_beats};
use rmhmusic::engine::songs::scoring::{Mode, Record, check_run};
use rmhmusic::engine::songs::spot::{Segment, SpotAction, segment_song, spot_bpm, spot_reducer, spot_segments};
use rmhmusic::engine::songs::transpose::{song_for_range, version_for};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

/// Equal, but for the last digits of a float; a field one side leaves out is the other's null.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => (a.as_f64().unwrap() - b.as_f64().unwrap()).abs() < 1e-7,
        (Value::Array(a), Value::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b)),
        (Value::Object(a), Value::Object(b)) => {
            a.iter().all(|(k, v)| same(v, b.get(k).unwrap_or(&Value::Null)))
                && b.iter().all(|(k, v)| a.contains_key(k) || v.is_null())
        }
        _ => a == b,
    }
}

#[track_caller]
fn equal(kind: &str, line: usize, mine: impl Serialize, theirs: &Value) {
    let mine = serde_json::to_value(mine).unwrap();
    assert!(
        same(&mine, theirs),
        "line {line}, {kind}\n  Rust       {}\n  TypeScript {}",
        &mine.to_string().chars().take(1500).collect::<String>(),
        &theirs.to_string().chars().take(1500).collect::<String>()
    );
}

fn read<T: DeserializeOwned>(v: &Value) -> T {
    serde_json::from_value(v.clone()).unwrap_or_else(|e| panic!("{e}: {v}"))
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap()
}

fn action(v: &Value) -> Action {
    let letter = || read::<Letter>(&v["letter"]);
    let int = |key: &str| v[key].as_i64().unwrap() as i32;
    let pitch = || read::<Pitch>(&v["pitch"]);
    match text(&v["type"]) {
        "insertNote" => Action::InsertNote { letter: letter() },
        "insertPitch" => Action::InsertPitch { pitch: pitch() },
        "addHead" => Action::AddHead { pitch: pitch() },
        "insertRest" => Action::InsertRest,
        "setDuration" => Action::SetDuration { dur: read::<Dur>(&v["dur"]) },
        "toggleDot" => Action::ToggleDot,
        "setAccidental" => Action::SetAccidental { alter: int("alter") },
        "shiftOctave" => Action::ShiftOctave { by: int("by") },
        "shiftPitch" => Action::ShiftPitch { semitones: int("semitones") },
        "toggleTie" => Action::ToggleTie,
        "setFret" => Action::SetFret { string: int("string"), fret: int("fret") },
        "addChord" => Action::AddChord { symbol: text(&v["symbol"]).to_owned() },
        "deleteEvent" => Action::DeleteEvent,
        "moveCursor" => Action::MoveCursor { delta: int("delta") },
        "moveCursorTo" => Action::MoveCursorTo { measure: int("measure"), event: int("event") },
        "addMeasure" => Action::AddMeasure,
        "deleteMeasure" => Action::DeleteMeasure,
        "setMeta" => Action::SetMeta { patch: read::<MetaPatch>(&v["patch"]) },
        "markSaved" => Action::MarkSaved { doc: None },
        "undo" => Action::Undo,
        "redo" => Action::Redo,
        other => panic!("{other}"),
    }
}

fn source(v: &Value) -> Source {
    match text(v) {
        "mic" => Source::Mic,
        "midi" => Source::Midi,
        "keys" => Source::Keys,
        _ => Source::Screen,
    }
}

fn event(v: &Value) -> Event {
    let f = |key: &str| v[key].as_f64().unwrap();
    let n = |key: &str| v[key].as_u64().unwrap() as u32;
    match text(&v["type"]) {
        "start" => Event::Start { at: f("at") },
        "begin" => Event::Begin {
            token: n("token"),
            t0: f("t0"),
            beat_ms: f("beatMs"),
            latency_ms: f("latencyMs"),
            calibrated: v["calibrated"].as_bool().unwrap(),
        },
        "skip" => Event::Skip,
        "tick" => Event::Tick { at: f("at") },
        "note" => {
            let note = &v["note"];
            Event::Note(NoteEvent {
                on: note["type"] == "on",
                midi: note["midi"].as_i64().unwrap() as i32,
                velocity: 1.0,
                time: note["time"].as_f64().unwrap(),
                source: source(&note["source"]),
                cents: None,
            })
        }
        "stop" => Event::Stop(read(&v["why"])),
        "answered" => Event::Answered { attempt: n("attempt"), outcome: read(&v["outcome"]) },
        "retry" => Event::Retry,
        "again" => Event::Again,
        other => panic!("{other}"),
    }
}

/// The state as the TypeScript's machine writes it.
fn written(s: &State) -> Value {
    let mut out = json!({ "mode": s.mode, "runs": s.runs, "pitches": s.pitches, "onsets": s.onsets });
    let more = match &s.phase {
        Phase::Ready { stopped } => json!({ "kind": "ready", "stopped": stopped }),
        Phase::Waiting { index, wrong, counts, since, last_wrong } => json!({
            "kind": "waiting", "index": index, "wrong": wrong, "counts": counts, "since": since,
            "lastWrong": last_wrong,
        }),
        Phase::Counting { token } => json!({ "kind": "counting", "token": token }),
        Phase::Playing { t0, beat_ms, latency_ms, mic_onset_ms, cursor, notes, extras } => json!({
            "kind": "playing", "t0": t0, "beatMs": beat_ms, "latencyMs": latency_ms, "micOnsetMs": mic_onset_ms,
            "cursor": cursor, "notes": notes, "extras": extras,
        }),
        Phase::Saving { summary, record, attempt } => {
            json!({ "kind": "saving", "summary": summary, "record": record, "attempt": attempt })
        }
        Phase::Failed { summary, record, attempt } => {
            json!({ "kind": "failed", "summary": summary, "record": record, "attempt": attempt })
        }
        Phase::Done { after, summary, record } => {
            let kind = match after {
                After::Saved => "saved",
                After::SignedOut => "signed-out",
                After::Unsaved => "unsaved",
            };
            json!({ "kind": kind, "summary": summary, "record": record })
        }
    };
    out.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    out
}

fn effect(e: &Effect) -> Value {
    match e {
        Effect::Prepare { token } => json!({ "type": "prepare", "token": token }),
        Effect::Halt => json!({ "type": "halt" }),
        Effect::Save { attempt, run, summary } => {
            json!({ "type": "save", "attempt": attempt, "run": run, "summary": summary })
        }
    }
}

fn marks(s: &State) -> Vec<Option<&'static str>> {
    s.marks().into_iter().map(|m| m.map(|right| if right { "right" } else { "wrong" })).collect()
}

fn parsed(xml: &str) -> Value {
    match musicxml::parse_music_xml(xml) {
        Ok(p) => json!({ "doc": p.doc, "warnings": p.warnings }),
        Err(error) => json!({ "error": error }),
    }
}

fn played(doc: &ScoreDoc, acts: &[Value]) -> Vec<Value> {
    let mut p = player::Player::new(playback::build_timeline(doc), f64::from(doc.meta.bpm));
    let mut heard = Vec::new();
    let mut now = 0.0;
    let mut due: Option<f64> = None;
    let mut acts = acts.iter().peekable();
    let after = |wait: Option<f64>, now: f64, due: &mut Option<f64>| {
        if let Some(wait) = wait {
            *due = Some(now + wait);
        }
    };
    for _ in 0..2000 {
        // An act happens at its own time, before whatever is due later than it.
        if let Some(act) = acts.peek() {
            let at = act[0].as_f64().unwrap();
            if due.is_none_or(|d| at <= d + 1e-7) {
                let act = acts.next().unwrap();
                now = at;
                match text(&act[1]) {
                    "loop" => {
                        p.set_loop(Some((act[2].as_u64().unwrap() as usize, act[3].as_u64().unwrap() as usize)));
                    }
                    "play" => after(p.play(Some(0), now), now, &mut due),
                    "speed" => after(p.set_speed(act[2].as_f64().unwrap(), now), now, &mut due),
                    "seek" => after(p.seek(act[2].as_u64().unwrap() as usize, now), now, &mut due),
                    other => panic!("{other}"),
                }
                continue;
            }
        }
        let Some(at) = due.take() else { break };
        now = at;
        let fired = p.fire(now);
        for voice in &fired.voices {
            heard.push(json!(["on", now, voice.midi]));
        }
        if let Some(i) = fired.position {
            heard.push(json!(["at", now, i]));
        }
        if fired.ended {
            heard.push(json!(["end", now]));
        }
        after(fired.wait, now, &mut due);
    }
    heard
}

#[test]
fn songs_scores_and_the_songbook_are_as_the_typescript_has_them() {
    let other = std::env::var("SONGS_TRACE").ok().map(|f| std::fs::read_to_string(f).unwrap());
    let all = other.as_deref().unwrap_or(include_str!("data/songs.jsonl"));
    let mut cases = 0;
    for (n, line) in all.lines().enumerate() {
        let c: Vec<Value> = serde_json::from_str(line).unwrap();
        let kind = text(&c[0]);
        let song = || read::<Song>(&c[1]);
        let doc = || read::<ScoreDoc>(&c[1]);
        cases += 1;
        match kind {
            "song" => {
                let s = song();
                equal(kind, n, notes_of(&s), &c[2]);
                equal(kind, n, song_beats(&s), &c[3]);
                let phrases: Vec<Value> = [0, 3, 9, 200]
                    .iter()
                    .map(|&i| {
                        let (from, to) = phrase_at(&s, i);
                        json!({ "from": from, "to": to })
                    })
                    .collect();
                equal(kind, n, phrases, &c[4]);
            }
            "layout" => {
                let laid = score_layout(&song(), read::<Version>(&c[2]), c[3].as_f64().unwrap());
                equal(kind, n, laid, &c[4]);
            }
            "range" => {
                let (moved, semitones) = song_for_range(&song(), VoiceRange::parse(text(&c[2])).unwrap());
                equal(kind, n, json!({ "song": moved, "semitones": semitones }), &c[3]);
            }
            "record" => {
                let (s, record) = (song(), read::<Record>(&c[2]));
                equal(kind, n, check_run(&s, &record), &c[3]);
                equal(kind, n, spot_segments(&s, &record), &c[4]);
            }
            "segment" => {
                let (s, seg) = (song(), read::<Segment>(&c[2]));
                let cut = segment_song(&s, seg.from, seg.to);
                equal(kind, n, [50.0, 60.0, 73.0, 100.0, 140.0].map(|p| spot_bpm(&s, p)), &c[4]);
                equal(kind, n, cut, &c[3]);
            }
            "spot" => {
                let segments: Vec<Segment> = read(&c[1]);
                let mut spot = spot_reducer(None, SpotAction::Open(segments, read::<Mode>(&c[2])));
                for step in c[3].as_array().unwrap() {
                    let action = match text(&step[0]["type"]) {
                        "next" => SpotAction::Next,
                        "toggle-loop" => SpotAction::ToggleLoop,
                        _ => SpotAction::Pass(read(&step[0]["record"])),
                    };
                    spot = spot_reducer(spot, action);
                    equal(kind, n, &spot, &step[1]);
                }
            }
            "machine" => {
                let mut s = State::new(&song(), read::<Version>(&c[2]), read::<Mode>(&c[3]));
                for step in c[4].as_array().unwrap() {
                    let effects = s.step(event(&step[0]));
                    equal(kind, n, written(&s), &step[1]);
                    equal(kind, n, effects.iter().map(effect).collect::<Vec<_>>(), &step[2]);
                    equal(kind, n, s.cursor(), &step[3]);
                    equal(kind, n, marks(&s), &step[4]);
                    equal(kind, n, s.next_due(), &step[5]);
                }
            }
            "editor" => {
                let steps = c[1].as_array().unwrap();
                // The blank it began with is read back from the first document a step shows.
                let instrument = ["guitar", "bass", "piano", "voice", "ukulele", "other"];
                let found = instrument.iter().find_map(|name| {
                    let start = editor::initial_state(rmhmusic::engine::score::blank::blank_score(
                        rmhmusic::engine::songs::library::Instrument::parse(name).unwrap(),
                    ));
                    replay(start, steps, false).map(|_| *name)
                });
                let name = found.unwrap_or("guitar");
                let start = editor::initial_state(rmhmusic::engine::score::blank::blank_score(
                    rmhmusic::engine::songs::library::Instrument::parse(name).unwrap(),
                ));
                replay(start, steps, true);
            }
            "doc" => {
                let d = doc();
                let mine = json!({
                    "flagged": editor::flagged_measures(&d),
                    "ties": ties::tie_pairs(&d),
                    "song": melody::score_to_song(&d, "a", "T", "C"),
                    "timeline": playback::build_timeline(&d),
                });
                equal(kind, n, mine, &c[2]);
            }
            "scorelayout" => {
                let (d, width) = (doc(), c[2].as_f64().unwrap());
                let laid = layout::layout_score(&d, width);
                let rects: Vec<_> =
                    [0, 1, 3].iter().flat_map(|&m| [0, 1, 5].map(|e| layout::cursor_rect(&laid, &d, m, e))).collect();
                equal(kind, n, &laid, &c[3]);
                equal(kind, n, rects, &c[4]);
                equal(kind, n, layout::event_at(&laid, width / 3.0, 30.0), &c[5]);
            }
            "toxml" => {
                equal(kind, n, musicxml::to_music_xml(&doc(), "A <\"title\"> & more", "O'Neil"), &c[2]);
            }
            "xml" => equal(kind, n, parsed(text(&c[1])), &c[2]),
            "ranges" => {
                let tl = playback::build_timeline(&doc());
                let index = |m, e| playback::index_of_event(&tl, m, e).map_or(-1, |i| i as i64);
                let mine: Vec<Value> = [0, 1, 2, 9]
                    .iter()
                    .map(|&m| {
                        let range = playback::measure_range(&tl, m).map(|(from, to)| json!({ "from": from, "to": to }));
                        json!([range, index(m, 0), index(m, 2)])
                    })
                    .collect();
                equal(kind, n, mine, &c[2]);
            }
            "tabs" => {
                let d = doc();
                let mine: Vec<_> = d
                    .measures
                    .iter()
                    .flat_map(|m| &m.events)
                    .flat_map(|e| &e.heads)
                    .map(|h| layout::derive_tab(h, &d.meta.tuning, d.meta.capo, -12))
                    .collect();
                equal(kind, n, mine, &c[2]);
            }
            "player" => {
                let mut mine = played(&doc(), c[2].as_array().unwrap());
                let theirs = c[3].as_array().unwrap();
                // A looping run is cut off by the trace, not by the player.
                if theirs.last().is_none_or(|last| last[0] != "end") {
                    mine.truncate(theirs.len());
                }
                equal(kind, n, mine, &c[3]);
            }
            "versionfor" => {
                let version =
                    version_for(Instrument::parse(text(&c[1])).unwrap(), c[2].as_str().and_then(VoiceRange::parse));
                equal(kind, n, version, &c[3]);
            }
            "key" => {
                let p = &c[1];
                let flag = |k: &str| p[k].as_bool().unwrap();
                let mine = editor_keys::key_to_action(
                    text(&p["key"]),
                    flag("shiftKey"),
                    flag("ctrlKey"),
                    flag("metaKey"),
                    flag("altKey"),
                );
                assert_eq!(mine, (!c[2].is_null()).then(|| action(&c[2])), "line {n}, key {p}");
            }
            "gate" => {
                let h = Hearing {
                    started_at: c[1]["startedAt"].as_f64().unwrap(),
                    ends_at: c[1]["endsAt"].as_f64().unwrap(),
                    cancelled_at: c[1]["cancelledAt"].as_f64(),
                };
                equal(kind, n, takes_note(Some(&h), c[2].as_f64().unwrap(), source(&c[3])), &c[4]);
            }
            "folders" => {
                let folders: Vec<FolderRow> = read(&c[1]);
                let mine: Vec<Value> =
                    folder_lines(&folders).into_iter().map(|(f, depth)| json!([f.id, depth])).collect();
                equal(kind, n, mine, &c[2]);
            }
            "search" => equal(kind, n, search_text(text(&c[1])), &c[2]),
            other => panic!("{other}"),
        }
    }
    println!("{cases} cases");
    assert!(cases > 100);
}

/// The editor's steps again; None at the first difference, or a panic when `hold`.
fn replay(mut s: editor::State, steps: &[Value], hold: bool) -> Option<()> {
    for (i, step) in steps.iter().enumerate() {
        let next = editor::reduce(&s, &action(&step[0]));
        let changed = next.is_some();
        if let Some(next) = next {
            s = next;
        }
        let checks = [
            (json!(changed), &step[1]),
            (if step[2].is_null() { Value::Null } else { serde_json::to_value(&s.doc).unwrap() }, &step[2]),
            (json!(s.cursor), &step[3]),
            (json!([s.duration, s.dots, s.accidental, s.octave, s.past.len(), s.future.len()]), &step[4]),
        ];
        for (mine, theirs) in checks {
            if !same(&mine, theirs) {
                assert!(!hold, "editor step {i}, {}: Rust {mine}, TypeScript {theirs}", step[0]);
                return None;
            }
        }
    }
    Some(())
}
