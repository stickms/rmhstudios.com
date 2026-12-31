//! The editor's logic against the TypeScript's: seeded runs `trace.ts` wrote, repeated here step by step.

use std::rc::Rc;

use kit::tape::Music;
use serde_json::{Value, json};
use slice_it_editor::editor::api_client::{self, SaveChartInput};
use slice_it_editor::editor::api_schemas::{ChartDto, RevisionKind};
use slice_it_editor::editor::artefacts::{ArtefactsInput, EditorArtefacts, StoredAnalysis, build_artefacts};
use slice_it_editor::editor::clipboard::ClipboardResult;
use slice_it_editor::editor::commands::{retype_notes, set_duration};
use slice_it_editor::editor::generate::{GenerateOptions, build_generate_plan, plan_command};
use slice_it_editor::editor::lint::{build_lint_request, group_findings, issues_by_note, lint_wire_chart, run_lint};
use slice_it_editor::editor::nesting::{check_nesting, nested_delete, nested_move, nested_place, repair_nesting};
use slice_it_editor::editor::restore::{restore_version_command, version_preview_plan};
use slice_it_editor::editor::store::{EditorState, Saved, SelectMode};
use slice_it_editor::editor::types::{DIFFICULTIES, Difficulty, EditorNote, Slice, SvPoint, TimingPoint, to_slices};
use slice_it_editor::editor::{overview, playtest, snap, sv, uuid};
use slice_it_editor::engine::settings::Settings;
use slice_it_editor::engine::types::SliceSong;

fn num(x: f64) -> String {
    format!("{:x}", if x == 0.0 { 0.0f64 } else { x }.to_bits())
}

fn opt(x: Option<f64>) -> String {
    x.map_or_else(|| "-".to_owned(), num)
}

fn join<T>(items: impl IntoIterator<Item = T>, by: &str, one: impl Fn(T) -> String) -> String {
    items.into_iter().map(one).collect::<Vec<_>>().join(by)
}

fn state_text(s: &EditorState) -> String {
    let note = |n: &EditorNote| {
        format!(
            "{},{},{},{},{},{},{},{}",
            n.id,
            num(n.time),
            n.kind.word(),
            n.lane,
            opt(n.duration),
            opt(n.speed_multiplier),
            u8::from(n.selected),
            u8::from(n.auto)
        )
    };
    let charts = join(DIFFICULTIES, "|", |d| {
        format!("{}:{}:{}", d.word(), u8::from(s.charts[d].dirty), join(s.charts[d].notes.iter(), ";", note))
    });
    let timing = join(&s.timing_points, ";", |p| format!("{},{},{}", num(p.time), num(p.bpm), num(p.meter)));
    let svs = join(&s.sv_points, ";", |p| format!("{},{}", num(p.time), num(p.multiplier)));
    let history = [&s.undo_stack, &s.redo_stack].map(|stack| join(stack, ",", |c| c.kind.word().to_owned()));
    format!(
        "{charts}\n{timing}\n{svs}\n{}\n{}\n{}\n{}\n{}\n{}",
        history[0],
        history[1],
        s.revision,
        s.last_saved_revision,
        num(s.playhead),
        num(s.zoom)
    )
}

/// FNV-1a over UTF-16 units, as the script's.
fn fnv(text: &str) -> String {
    let hash = text.encode_utf16().fold(0x811c_9dc5u32, |h, unit| (h ^ u32::from(unit)).wrapping_mul(0x0100_0193));
    format!("{hash:x}")
}

/// The expected is a hash, or with `FULL=1` the text itself.
fn same(text: &str, expected: &Value, what: &str) {
    let expected = expected.as_str().unwrap();
    if expected.len() <= 8 && !expected.contains('\n') {
        assert_eq!(fnv(text), expected, "{what}\n{text}");
    } else {
        for (a, b) in text.lines().zip(expected.lines()) {
            assert_eq!(a, b, "{what}");
        }
        assert_eq!(text, expected, "{what}");
    }
}

/// Every number as a float, so that `1` is `1.0`.
fn floats(value: Value) -> Value {
    match value {
        Value::Number(n) => json!(n.as_f64().unwrap()),
        Value::Array(all) => all.into_iter().map(floats).collect(),
        Value::Object(all) => Value::Object(all.into_iter().map(|(k, v)| (k, floats(v))).collect()),
        other => other,
    }
}

fn from<T: serde::de::DeserializeOwned>(value: &Value) -> T {
    serde_json::from_value(value.clone()).unwrap_or_else(|e| panic!("{e}: {value}"))
}

fn f(value: &Value) -> f64 {
    value.as_f64().unwrap()
}

fn written(request: api_client::Request) -> Value {
    let body = request.body.map_or(Value::Null, |b| serde_json::from_str(&b).unwrap());
    floats(json!({ "url": request.path, "method": request.method, "body": body }))
}

struct Run {
    state: EditorState,
    built: EditorArtefacts,
    saved: Option<(u64, Saved)>,
    version: Option<Vec<Slice>>,
    duration: f64,
    bpm: f64,
}

fn open(opening: &Value) -> Run {
    let song: SliceSong = from(&opening["song"]);
    let dtos: Vec<ChartDto> = from(&opening["dtos"]);
    let mut state = EditorState::default();
    state.load(api_client::to_load_payload(&song, &dtos));
    let analysis: Option<StoredAnalysis> =
        kit::json::read(&opening["analysis"].to_string()).filter(|_| !opening["analysis"].is_null());
    assert_eq!(analysis.is_some(), !opening["analysis"].is_null(), "analysis");
    let fallback = to_slices(&state.charts.expert.notes);
    let input = ArtefactsInput { song_id: &song.id, duration: song.duration, bpm: song.bpm, fallback: &fallback };
    let built = build_artefacts(&input, analysis.as_ref());
    let text = [
        join(&built.beats, ",", |b| num(*b)),
        join(&built.pool, ";", |n| {
            format!("{},{},{},{},{}", num(n.time), num(n.strength), n.beat_index, num(n.fraction), num(n.beat_length))
        }),
        join(&built.envelope, ",", |b| b.to_string()),
        join(&built.ghosts, ";", |g| format!("{},{},{},{}", num(g.time), num(g.strength), g.lane, u8::from(g.kept))),
        if built.from_analysis { "analysis" } else { "chart" }.to_owned(),
    ]
    .join("\n");
    same(&text, &opening["artefacts"], "artefacts");
    same(&state_text(&state), &opening["state"], "opening");
    Run { state, built, saved: None, version: None, duration: song.duration, bpm: song.bpm }
}

fn lint(run: &mut Run, args: &Value) -> String {
    let s = &mut run.state;
    let request =
        build_lint_request(&s.charts, &s.timing_points, run.duration, s.revision, s.nesting_mode.word() != "off");
    let result = run_lint(&request);
    s.set_lint(result.clone());
    let notes = s.charts[s.active].notes.clone();
    let issues = issues_by_note(&result, s.active);
    let order = overview::issue_order(&notes, &issues);
    let current = args["current"].as_str();
    let bins = overview::density_bins(notes.iter().map(|n| n.time), run.duration, 2.0);
    let wire_notes: Vec<_> =
        build_lint_request(&s.charts, &[], run.duration, 0, false).charts[s.active as usize].notes.clone();
    let wire = lint_wire_chart(s.active, &wire_notes, run.duration, Some(&s.timing_points), Some(run.bpm));
    let id = |found: Option<&overview::IssueRef>| found.map_or_else(|| "-".to_owned(), |r| r.note_id.clone());
    [
        join(&result.findings, "\n", |x| {
            format!(
                "{},{},{},{},{},{}",
                x.difficulty.word(),
                x.code.word(),
                x.severity.word(),
                x.note_id.as_deref().unwrap_or("-"),
                num(x.time),
                x.message
            )
        }),
        format!("{} {} {}", result.errors, result.warnings, result.blocked),
        join(result.per_difficulty, " ", |c| format!("{}/{}", c.errors, c.warnings)),
        join(group_findings(&result, None), " ", |g| format!("{}*{}", g.code.word(), g.findings.len())),
        join(&order, " ", |r| format!("{}:{}", r.note_id, r.severity.word())),
        id(overview::next_issue(&order, s.playhead, current)),
        id(overview::prev_issue(&order, s.playhead, current)),
        join(overview::error_times(&result.findings, s.active), " ", num),
        join(&bins, " ", |b| format!("{}{}", b.count, if b.over { "!" } else { "" })),
        join(overview::densest_stretches(&bins, 3, 5), " ", |d| {
            format!("{}-{}:{}:{}", d.start, d.end, d.notes, num(d.nps))
        }),
        join(&wire, "\n", |x| {
            format!("{},{},{},{}", x.code.word(), x.note_id.as_deref().unwrap_or("-"), num(x.time), x.message)
        }),
        join(check_nesting(&s.charts), " ", |v| format!("{}:{}", v.difficulty.word(), v.note_id)),
    ]
    .join("\n")
}

fn pure(run: &Run, args: &Value) -> String {
    let s = &run.state;
    let points = &s.timing_points;
    let (t, beats, division) = (f(&args["t"]), f(&args["beats"]), from::<u32>(&args["division"]));
    let table = sv::build_sv_table(&s.sv_points);
    let bar = snap::bar_beat_at(t, points);
    let range = playtest::selection_range(s);
    [
        num(snap::beat_at(t, points)),
        num(snap::time_at_beat(beats, points)),
        num(snap::snap_time(t, division, points)),
        num(snap::snap_step_seconds(t, division, points)),
        num(snap::meter_at(t, points)),
        snap::quantization_of(t, points).to_string(),
        snap::grid_weight((beats * 2.0 + 0.5).floor() / 2.0, 3.0).word().to_owned(),
        join([bar.bar, bar.beat, bar.fraction], " ", num),
        join(snap::grid_lines(t, t + f(&args["span"]), division, points, f(&args["max"])), " ", |l| {
            format!("{}:{}:{}", num(l.time), num(l.beat), l.weight.word())
        }),
        join(&table.cumulative, " ", |c| num(*c)),
        num(sv::sv_at(&table, t)),
        num(sv::scroll_offset(&table, t, s.playhead)),
        num(sv::time_at_scroll(&table, t)),
        overview::clock_text(t),
        num(overview::time_at_fraction(f(&args["fraction"]), run.duration)),
        range.map_or_else(|| "-".to_owned(), |r| format!("{} {}", num(r.start), num(r.end))),
    ]
    .join("\n")
}

fn step(run: &mut Run, op: &str, args: &Value, answer: &Value) {
    let s = &mut run.state;
    let active = s.active;
    let selected = s.selected_notes();
    let answered = |result: ClipboardResult, what: &str| {
        assert_eq!(floats(serde_json::to_value(result).unwrap()), floats(answer.clone()), "{what}");
    };
    match op {
        "place" => {
            let note: EditorNote = from(&args["note"]);
            assert_eq!(uuid::new_note_id(), note.id);
            let command = nested_place(s.nesting_mode, &s.charts, active, note);
            s.apply(command, false);
        }
        "delete" => {
            let command = nested_delete(s.nesting_mode, &s.charts, active, &selected);
            s.apply(command, false);
        }
        "move" | "drag" => {
            let (dt, dl) = (f(&args["dt"]), from(&args["dl"]));
            let command = nested_move(s.nesting_mode, &s.charts, active, &selected, dt, dl, s.keys);
            s.apply(command, from(&args["merge"]));
        }
        "retype" if !selected.is_empty() => {
            s.apply(Some(retype_notes(active, &selected, from(&args["type"]))), false);
        }
        "duration" if !selected.is_empty() => {
            s.apply(Some(set_duration(active, &selected, f(&args["duration"]))), false);
        }
        "retype" | "duration" => {}
        "select" => s.set_selection(&from::<Vec<String>>(&args["ids"]), from::<SelectMode>(&args["mode"])),
        "selectAll" => s.select_all(),
        "clearSelection" => s.clear_selection(),
        "undo" => s.undo(),
        "redo" => s.redo(),
        "copy" => answered(s.copy(), op),
        "cut" => answered(s.cut(), op),
        "paste" => answered(s.paste(from(&args["mirrored"])), op),
        "duplicate" => answered(s.duplicate(), op),
        "mirror" => answered(s.mirror(), op),
        "quantize" => answered(s.quantize(), op),
        "scale" => answered(s.scale_timing(f(&args["percent"])), op),
        "insertTime" => answered(s.insert_time(), op),
        "removeTime" => answered(s.remove_time(), op),
        "playhead" => {
            s.set_playhead(f(&args["at"]));
            s.set_zoom(f(&args["zoom"]));
        }
        "snap" => {
            s.set_snap(from(&args["snap"]));
            s.set_snap_enabled(from(&args["enabled"]));
        }
        "nesting" => s.set_nesting_mode(from(&args["mode"])),
        "active" => s.set_active(from(&args["difficulty"])),
        "timing" => s.set_timing_points(from::<Vec<TimingPoint>>(&args["points"])),
        "sv" => {
            let next = if args["remove"] == true {
                sv::without_sv_point(&s.sv_points, s.sv_points.first().map_or(f(&args["time"]), |p| p.time))
            } else {
                let point = SvPoint { time: f(&args["time"]), multiplier: f(&args["multiplier"]) };
                sv::with_sv_point(&s.sv_points, point)
            };
            s.set_sv_points(next);
        }
        "repair" => {
            let command = repair_nesting(&s.charts);
            s.apply(command, false);
        }
        "generate" => {
            let mut options = args["options"].clone();
            if options["difficulty"] == "all" {
                options["difficulty"] = Value::Null;
            }
            let options: GenerateOptions = from(&options);
            let plan = build_generate_plan(&s.charts, &run.built.pool, run.duration, options);
            let added = plan.by_difficulty.iter().map(|p| p.added.len()).collect::<Vec<_>>();
            let got = json!({
                "generated": plan.total_generated,
                "kept": plan.total_kept_authored,
                "removed": plan.total_removed,
                "added": added,
            });
            assert_eq!(floats(got), floats(answer.clone()), "generate");
            if from(&args["apply"]) {
                let command = plan_command(&s.charts, &plan, "Generate notes");
                s.apply(command, false);
            }
        }
        "keepVersion" => run.version = Some(to_slices(&s.charts[active].notes)),
        "restore" => {
            if let Some(version) = &run.version {
                let notes = s.charts[active].notes.clone();
                let plan = version_preview_plan(active, &notes, version);
                let got = json!({
                    "added": plan.added.len(),
                    "removed": plan.removed.len(),
                    "kept": plan.kept_authored,
                });
                assert_eq!(floats(got), floats(answer.clone()), "restore");
                let command = restore_version_command(active, &notes, version, "Restore version");
                s.apply(command, false);
            }
        }
        "send" => {
            let lists = from::<Vec<Difficulty>>(&args["difficulties"])
                .into_iter()
                .map(|d| (d, Rc::clone(&s.charts[d].notes)))
                .collect();
            run.saved = Some((s.revision, lists));
        }
        "saved" => {
            if let Some((revision, lists)) = &run.saved {
                s.mark_saved(*revision, lists, 0.0);
            }
        }
        "save" => {
            let chart_id = s.chart_ids[active as usize].clone().unwrap_or_else(|| "none".to_owned());
            let timing = args["timing"] == true;
            let save = api_client::save_request(&SaveChartInput {
                chart_id: &chart_id,
                notes: to_slices(&s.charts[active].notes),
                timing_points: timing.then_some(&s.timing_points),
                sv_points: timing.then_some(&s.sv_points),
                kind: from::<RevisionKind>(&args["kind"]),
                label: args["label"].as_str(),
                keepalive: false,
            });
            let publish = api_client::publish_request("a b", args["status"].as_str().unwrap());
            let list = api_client::list_revisions_request("c/1", api_client::VERSIONS_LIMIT);
            let got: Value = [save, publish, list].into_iter().map(written).collect();
            assert_eq!(got, floats(answer.clone()), "save");
        }
        "lint" => {
            let text = lint(run, args);
            same(&text, answer, "lint");
        }
        "pure" => same(&pure(run, args), answer, "pure"),
        other => panic!("no such step: {other}"),
    }
}

#[test]
fn the_typescript_runs_come_out_the_same() {
    let paths = std::env::var("EDITOR_TRACES")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/editor.jsonl").to_owned());
    let mut runs = 0;
    for line in std::fs::read_to_string(&paths).unwrap().lines() {
        let trace: Value = serde_json::from_str(line).unwrap();
        let mut state = i32::try_from(trace["seed"].as_i64().unwrap()).unwrap();
        uuid::set_random_source(Some(Box::new(move |out| {
            out.iter_mut().for_each(|b| *b = (kit::js::mulberry32(&mut state) * 256.0) as u8);
        })));
        let mut run = open(&trace["opening"]);
        for (i, one) in trace["steps"].as_array().unwrap().iter().enumerate() {
            let op = one["op"].as_str().unwrap();
            step(&mut run, op, &one["args"], &one["answer"]);
            let what = format!("seed {} step {i} {op}", trace["seed"]);
            same(&state_text(&run.state), &one["state"], &what);
        }
        runs += 1;
    }
    assert!(runs > 0);
}

#[test]
fn a_song_is_opened_by_two_requests() {
    let seed = api_client::seed_request("s1");
    assert_eq!((seed.method, seed.path.as_str()), ("POST", "/api/slice-it/charts"));
    let body: Value = serde_json::from_str(&seed.body.unwrap()).unwrap();
    assert_eq!(body, json!({ "songId": "s1", "keys": 2 }));
    assert_eq!(api_client::song_request("a/b c").path, "/api/slice-it/songs/a%2Fb%20c");
    assert_eq!(api_client::revision_request("c", "r").path, "/api/slice-it/charts/c/revisions/r");
    assert_eq!(api_client::misses_request("c").path, "/api/slice-it/charts/c/misses");
    assert_eq!(api_client::error_message(422, r#"{"error":"No."}"#), "No.");
    assert_eq!(api_client::error_message(500, "oops"), "Request failed (500)");
}

#[test]
fn a_playtest_starts_loops_and_leaves_the_playhead() {
    let mut state = EditorState::default();
    let song: SliceSong = from(&json!({ "id": "s", "duration": 30, "bpm": 120, "audioUrl": "/a.mp3" }));
    state.load(api_client::to_load_payload(&song, &[]));
    state.set_playhead(3.0);
    let player = Settings::default();
    let mut music = Music::default();
    let (mut session, fx) =
        playtest::start_editor_playtest(&mut state, false, &player, &music, 0.0, false, &Default::default()).unwrap();
    assert!(state.playtesting && !fx.is_empty());
    assert_eq!(session.map_id(), "editor:s");
    assert_eq!(playtest::assert_submittable(session.map_id()), Err(playtest::PlaytestForbidden));
    assert!(session.run_summary().is_err());
    // Nothing moves before the track is there.
    assert_eq!(session.tick(&music, 1.0), (3.0, Vec::new()));
    assert!(!session.loaded(&music, 2.0).is_empty());
    music.at = 7.5;
    music.duration = 30.0;
    assert_eq!(session.tick(&music, 3.0).0, 7.5);
    let (at, _) = playtest::stop_editor_playtest(&mut state, Some(session), &music);
    assert_eq!((at, state.playhead, state.playtesting), (7.5, 7.5, false));
}

#[test]
fn what_the_runs_do_not_reach() {
    use slice_it_editor::editor::lint_runner::LintRunner;
    use slice_it_editor::editor::restore::group_versions_by_day;

    uuid::set_random_source(Some(Box::new(|out| out.fill(0xff))));
    assert_eq!(uuid::uuidv7(1_700_000_000_123.9), "018bcfe5-687b-7fff-bfff-ffffffffffff");

    let state = EditorState::default();
    let request = build_lint_request(&state.charts, &state.timing_points, 30.0, 4, true);
    let mut runner = LintRunner::default();
    assert_eq!(runner.schedule(request.clone(), 0.0), 300.0);
    runner.schedule(request.clone(), 100.0);
    assert!(runner.poll(300.0).is_none());
    assert_eq!(runner.poll(400.0).map(|r| r.revision), Some(4));
    assert!(runner.poll(500.0).is_none() && runner.flush().is_none());
    runner.schedule(build_lint_request(&state.charts, &[], 30.0, 3, true), 0.0);
    assert!(runner.flush().is_none(), "older than what was given out");

    let rows = ["2026-01-02T10", "2026-01-02T01", "2026-01-01T23"];
    let groups = group_versions_by_day(&rows, |row| row[..10].to_owned());
    assert_eq!(groups.iter().map(|g| g.items.len()).collect::<Vec<_>>(), [2, 1]);
}
