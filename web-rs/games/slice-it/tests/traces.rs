//! The engine is the TypeScript one: `pnpm games:traces slice-it 4000` plays that many runs in both. A run is one line:
//! what it began with, then each call with the clock it was made at, and a hash of all there is to see afterwards.
//! `SLICE_DUMP=<seed>` prints what Rust sees at the first call that differs.

use std::io::{BufRead, BufReader};
use std::path::Path;

use kit::tape::{Command, Music};
use serde_json::{Map, Value, json};
use slice_it::engine::constants::{self as c, HitResult};
use slice_it::engine::game::{Effect, Env, GameEngine, PracticeLoop, sfx};
use slice_it::engine::input::{self, Keybinds};
use slice_it::engine::integrity::{self, Claim};
use slice_it::engine::run::{RunSummary, SubmitStatus, Submitter, run_summary};
use slice_it::engine::settings::{self, GameStatus, PlayingChart, RunState, Settings};
use slice_it::engine::types::{BeatMap, Modifiers};
use slice_it::engine::{course, drill, hit_sound_pool, modifiers, nested_chart, pools, replay, scoring, session};

/// As the kit's JSON writes it, which is how a save and a request go.
fn value<T: serde::Serialize + ?Sized>(of: &T) -> Value {
    serde_json::from_str(&kit::json::write(of).expect("no JSON")).expect("bad JSON")
}

fn read<T: serde::de::DeserializeOwned>(of: &Value) -> T {
    kit::json::read(&of.to_string()).unwrap_or_else(|| panic!("not read: {of}"))
}

/// As the trace writes it: keys in order, numbers as script prints them.
fn canonical(value: &Value, out: &mut String) {
    match value {
        Value::Array(all) => {
            out.push('[');
            for (i, one) in all.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                canonical(one, out);
            }
            out.push(']');
        }
        Value::Object(all) => {
            out.push('{');
            for (i, (key, one)) in all.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&Value::String(key.clone()).to_string());
                out.push(':');
                canonical(one, out);
            }
            out.push('}');
        }
        Value::Number(n) => match n.as_f64() {
            Some(0.0) => out.push('0'),
            // Script writes these in full; serde_json with an exponent.
            Some(x) if x.abs() >= 1e-6 && x.abs() < 1e-5 => out.push_str(&x.to_string()),
            Some(x) if x.fract() == 0.0 && x.abs() < 1e15 => out.push_str(&(x as i64).to_string()),
            _ => out.push_str(&n.to_string()),
        },
        other => out.push_str(&other.to_string()),
    }
}

/// FNV-1a.
fn hash(text: &str) -> u32 {
    text.bytes().fold(0x811c_9dc5, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193))
}

/// The call an effect is in the TypeScript.
fn called(effect: &Effect) -> Option<Value> {
    Some(match effect {
        Effect::Tape(command) => match command {
            Command::Stop => json!(["stop"]),
            Command::Rate(rate) => json!(["rate", rate]),
            Command::Play(lead) => json!(["play", lead]),
            Command::Pause => json!(["pause"]),
            Command::Seek(to) => json!(["seek", to]),
            Command::Ready(url) => json!(["preload", url]),
            Command::Sample { url, gain, rate, instead } => {
                let instead = instead.as_deref().expect("a sample has its stand-in");
                assert_eq!(*instead, sfx(880.0, 0.1, instead.gain[1].1));
                json!(["file", url, gain, rate])
            }
            other => panic!("not asked for in a run: {other:?}"),
        },
        Effect::Sound(sound) => {
            let volume = sound.gain[1].1;
            if sound.gain[1].0 == 0.005 {
                json!(["sfx", sound.pitch[1].1, sound.secs, volume])
            } else {
                let kind = format!("{:?}", sound.wave).to_lowercase();
                json!(["tick", sound.pitch[0].1, kind, sound.gain[2].0, volume, sound.at])
            }
        }
        Effect::Vibrate(ms) => json!(["vibrate", ms]),
        Effect::Score(report) => json!(["score", value(report)]),
        Effect::Finish(report) => json!(["finish", value(report)]),
        Effect::Status(_) => return None,
    })
}

struct Played {
    map: BeatMap,
    settings: Settings,
    run: RunState,
    engine: GameEngine,
    multiplayer: bool,
    autoplay: bool,
    practice: bool,
}

impl Played {
    fn new(start: &Value) -> Self {
        let blob = json!({ "state": start["settings"], "version": 10 });
        let (settings, migrated) = Settings::load(Some(&blob.to_string()));
        assert!(!migrated);
        let mut engine = GameEngine::new();
        engine.seed_dice(start["dice"].as_i64().expect("dice") as i32);
        engine.haptics = start["haptics"].as_f64();
        let run = RunState {
            status: GameStatus::Playing,
            run_token: start["runToken"].as_str().map(str::to_owned),
            playing_chart: read::<Option<PlayingChart>>(&start["playingChart"]),
            ..RunState::default()
        };
        let flag = |key: &str| start[key].as_bool().expect("a flag");
        Self {
            map: read(&start["map"]),
            settings,
            run,
            engine,
            multiplayer: flag("multiplayer"),
            autoplay: flag("autoplay"),
            practice: flag("practice"),
        }
    }

    fn act(&mut self, act: &Value) -> Value {
        let (op, args) = act.as_object().and_then(|act| act.iter().next()).expect("an act");
        let number = |key: &str| args[key].as_f64().unwrap_or_else(|| panic!("{op} has no {key}"));
        let music =
            Music { at: number("at"), render: number("render"), duration: number("duration"), ..Music::default() };
        let mut fx = Vec::new();
        let engine = &mut self.engine;
        let mut env =
            Env { settings: &self.settings, run: &mut self.run, music: &music, now: number("now"), fx: &mut fx };
        match op.as_str() {
            "load" => engine.load_map(self.map.clone(), &mut env, true),
            "setup" => {
                engine.set_multiplayer(self.multiplayer);
                engine.set_autoplay(self.autoplay);
                let range = (!args["loop"].is_null()).then(|| PracticeLoop {
                    start: args["loop"]["start"].as_f64().expect("start"),
                    end: args["loop"]["end"].as_f64().expect("end"),
                });
                engine.set_practice(self.practice, range);
            }
            "start" => engine.start(&mut env),
            "update" => engine.update(&mut env),
            "press" => engine.submit_input(&mut env, number("lane") as i32, args["pressed"].as_f64()),
            "release" => engine.submit_release(&mut env, number("lane") as i32),
            "pause" => engine.pause(&mut env),
            "resume" => engine.resume(&mut env),
            "reset" => engine.reset(&mut env, args["health"].as_f64()),
            "seek" => engine.seek(&mut env, number("to")),
            "unpause" => env.run.is_paused = false,
            "status" => {
                env.run.status = if args["to"] == "MENU" { GameStatus::Menu } else { GameStatus::Playing };
            }
            "replaySelf" => {
                engine.load_replay(engine.replay_log().to_vec());
                engine.reset(&mut env, None);
            }
            "advanceReplay" => engine.advance_replay(&mut env, number("to")),
            "seekReplay" => engine.seek_replay(&mut env, number("to")),
            other => panic!("no call {other}"),
        }
        let whole = matches!(op.as_str(), "load" | "reset" | "replaySelf" | "seekReplay");
        self.snapshot(&music, &fx, whole)
    }

    fn snapshot(&self, music: &Music, fx: &[Effect], whole: bool) -> Value {
        let engine = &self.engine;
        let (offsets, times) = engine.recent_offsets();
        let kept = |i: usize| times[i] != 0.0;
        let offsets: Vec<f64> = (0..offsets.len()).filter(|&i| kept(i)).map(|i| offsets[i].into()).collect();
        let times: Vec<f64> = times.iter().filter(|t| **t != 0.0).map(|t| (*t).into()).collect();
        let slices = engine.slices();
        let run = &self.run;
        let summary = run_summary(run, &self.settings, self.multiplayer, Some(engine)).map(|summary| {
            let mut body = value(&summary);
            if summary.practice_aids {
                body["practiceAids"] = json!(true);
            }
            json!({ "body": body, "replay": summary.replay.as_ref().map(value) })
        });
        let (count, truncated) = engine.replay_stats();
        let hits: Vec<Value> = slices
            .iter()
            .enumerate()
            .filter(|(_, s)| s.hit == Some(true) || s.hit_time.is_some())
            .map(|(i, s)| json!([i, s.hit == Some(true), s.hit_time]))
            .collect();
        let processed: String = (0..slices.len()).map(|i| if engine.is_processed(i) { '1' } else { '0' }).collect();
        let targets = [0, 1].map(|lane| engine.targeted_slice(&self.settings, music, lane));
        let mut out = Map::new();
        let mut put = |key: &str, one: Value| out.insert(key.to_owned(), one);
        put("state", value(&engine.state(music)));
        put("stats", value(&engine.run_stats()));
        put("timing", value(&engine.timing_stats()));
        put("enough", value(&engine.timing_summary()));
        put("offsets", value(&offsets));
        put("times", value(&times));
        put(
            "run",
            json!({
                "status": run.status.word(), "songId": run.song_id, "score": run.score, "combo": run.combo,
                "maxCombo": run.max_combo, "accuracy": run.accuracy, "multiplier": run.multiplier,
                "isPaused": run.is_paused,
            }),
        );
        put("fx", Value::Array(fx.iter().filter_map(called).collect()));
        put("feedback", value(&engine.feedback));
        put("comboBreak", value(&engine.combo_break()));
        put("milestone", value(&engine.combo_milestone()));
        put("processed", json!(processed));
        put("hits", Value::Array(hits));
        put("holds", json!(engine.holds()));
        put("replay", json!([count, truncated]));
        put("log", value(engine.replay_log()));
        put("unrankable", json!(engine.is_unrankable()));
        put("summary", json!(summary));
        put("slices", if whole { value(slices) } else { Value::Null });
        put("targets", json!(targets));
        Value::Object(out)
    }
}

const RESULTS: [HitResult; 6] = c::JUDGEMENT_ORDER;

/// What the pure rules say (`pure` in `trace.ts`).
fn pure(map: &BeatMap, p: &Value) -> Value {
    let f = |key: &str| p[key].as_f64().unwrap_or_else(|| panic!("no {key}"));
    let a: Modifiers = read(&p["modifiers"]);
    let combo = f("combo") as u32;
    let n = f64::from(combo);
    let (offset, seconds, rate, scroll) = (f("offset"), f("seconds"), f("rate"), f("scrollSpeed"));
    let sections: Vec<drill::Section> = read(&p["sections"]);
    let log: Vec<drill::NoteLogEntry> = p["log"]
        .as_array()
        .expect("log")
        .iter()
        .map(|e| drill::NoteLogEntry {
            time: e[0].as_f64().expect("time"),
            result: RESULTS[e[1].as_u64().expect("result") as usize],
            offset: e[2].as_f64().expect("offset"),
        })
        .collect();
    let curve: Vec<(f64, f64)> = read::<Vec<Vec<f64>>>(&p["curve"]).iter().map(|e| (e[0], e[1])).collect();

    let mut run = session::start_session(read(&p["mode"]), f("rating"));
    let ids: Vec<String> = (0..9).map(|i| format!("c{i}")).collect();
    let ratings: Vec<Option<f64>> = read(&p["ratings"]);
    let charts: Vec<(&str, Option<f64>)> = ids.iter().map(String::as_str).zip(ratings).collect();
    let mut played = Vec::new();
    for turn in p["turns"].as_array().expect("turns") {
        let next = session::pick_next_chart(&run, &charts, "seed");
        played.push(next.map(str::to_owned));
        let done = session::SessionRun {
            accuracy: turn["accuracy"].as_f64().expect("accuracy"),
            cleared: turn["cleared"].as_bool().expect("cleared"),
            score: turn["score"].as_f64().expect("score"),
            duration: turn["duration"].as_f64().expect("duration"),
        };
        run = session::advance_session(&run, next.unwrap_or("x"), &done, Some(600.0));
    }

    let mut state = course::start_course(["a", "b", "c"].map(str::to_owned).into());
    let mut outcomes = Vec::new();
    for one in p["course"].as_array().expect("course") {
        let done = course::CourseRunResult {
            score: one["score"].as_f64().expect("score"),
            health: one["health"].as_f64().expect("health"),
            max_combo: one["maxCombo"].as_u64().expect("combo") as u32,
        };
        match course::advance(&state, done) {
            course::CourseOutcome::Continue(next) => {
                outcomes.push(json!({ "status": "continue", "state": value(&next) }));
                state = next;
                continue;
            }
            course::CourseOutcome::Complete(next) => {
                outcomes.push(json!({ "status": "complete", "state": value(&next) }));
            }
            course::CourseOutcome::Failed { cleared_songs, cumulative_score } => outcomes.push(
                json!({ "status": "failed", "clearedSongs": cleared_songs, "cumulativeScore": cumulative_score }),
            ),
        }
        break;
    }

    let mut drilling = drill::start_drill(sections[1], f("startRate"));
    let drills: Vec<drill::DrillState> = read::<Vec<f64>>(&p["drills"])
        .into_iter()
        .map(|accuracy| {
            drilling = drill::advance_drill(drilling, accuracy);
            drilling
        })
        .collect();

    let scale = scoring::timing_scale(&a);
    let result = scoring::judge(offset, scale);
    let claim = &p["claim"];
    let claimed = |key: &str| claim[key].as_f64().expect("claim");
    let verdict = integrity::check_consistency(&Claim {
        score: claimed("score"),
        accuracy: claimed("accuracy"),
        max_combo: claimed("maxCombo"),
        notes_resolved: Some(claimed("notesResolved")),
        chart_notes: Some(claimed("chartNotes")),
        duration_seconds: claimed("durationSeconds"),
        modifiers: Some(&a),
    });
    let elapsed = integrity::check_elapsed(n * 200.0, seconds, a.speed);
    let said = |v: &integrity::IntegrityVerdict| json!({ "reject": v.reject, "suspicions": v.suspicions });
    let timing =
        integrity::TimingSummary { samples: combo % 60, mean_ms: offset * 900.0, std_dev_ms: offset.abs() * 20.0 };
    let multiplier = scoring::calculate_score_multiplier(&a, false);
    let packed = nested_chart::pack_nested(&map.slices);
    let binds = Keybinds { lane1: "KeyD".into(), lane2: "ArrowLeft".into() };
    let extra = [vec!["KeyF".to_owned()], vec!["KeyD".to_owned()]];
    let mut dice = combo as i32;
    let setting = ["default", "random", "tick.wav", ""][(kit::js::mulberry32(&mut dice) * 4.0) as usize];
    let (stored, _) = Settings::load(p["blob"].as_str());

    let mut out = Map::new();
    let mut put = |key: &str, one: Value| out.insert(key.to_owned(), one);
    put("scale", json!(scale));
    put("result", json!(result.word()));
    put("multiplier", json!([multiplier, scoring::calculate_score_multiplier(&a, true)]));
    put("points", json!(scoring::points_for(result, combo, multiplier)));
    put("grade", json!(scoring::grade_for(offset.abs() * 2.0)));
    put("above", json!(scoring::next_grade_above(offset.abs() * 2.0).map(|g| g.0)));
    put("allowed", json!(scoring::misses_allowed_for(n * 37.0, combo % 90, combo % 200, 0.9)));
    put("ceiling", json!([scoring::max_plausible_score(seconds, Some(&a)), scoring::max_plausible_combo(seconds)]));
    put("verdict", said(&verdict));
    put("elapsed", said(&elapsed));
    put("timing", json!(integrity::check_timing(Some(&timing))));
    put("pool", json!([pools::pool_of(Some(&a)).word(), pools::pool_of_stored_row(Some(&a), Some(scroll)).word()]));
    put("normal", value(&modifiers::normalize_modifiers(p["raw"].as_str().expect("raw"))));
    put("unranked", value(&modifiers::unranked_reason(&a, combo.is_multiple_of(2))));
    put("active", json!(modifiers::active_modifier_keys(&a)));
    put("ranked", json!(modifiers::is_ranked_modifier_set(&a)));
    put("lobby", value(&modifiers::for_multiplayer(a)));
    let alpha = c::VISIBILITY_MODES.map(|mode| modifiers::visibility_alpha(offset.abs() * 2.0, mode, rate - 0.3));
    put("alpha", json!(alpha));
    put("drills", value(&drills));
    put("nextRate", json!([drill::next_rate(rate, true), drill::next_rate(rate, false)]));
    put("worst", value(&drill::worst_section(&log, &sections)));
    let breakdown: Vec<Value> = drill::section_breakdown(&log, &sections)
        .into_iter()
        .map(|(s, acc)| {
            json!({ "section": value(&s), "accuracy": { "notes": acc.notes, "value": acc.value, "misses": acc.misses } })
        })
        .collect();
    put("breakdown", Value::Array(breakdown));
    put("sampled", json!(drill::sample_curve(&curve, seconds.abs() / 10.0)));
    put("pace", json!(drill::pace_against(&drill::sample_curve(&curve, 32.0), seconds / 10.0, n)));
    put("played", json!(played));
    put("session", value(&run));
    put("outcomes", Value::Array(outcomes));
    put("weekly", json!(session::weekly_modifier_keys(&format!("2026-W{}", combo % 53))));
    put("week", json!(session::week_key_of(f("clock"))));
    put("trimmed", value(&nested_chart::trim_to_difficulty(map, a.difficulty).slices));
    put("packed", value(&packed));
    put("unpacked", value(&packed.as_ref().map(nested_chart::unpack_all)));
    put("seed", json!(replay::replay_seed(&map.id, &a)));
    put("fromReplay", value(&replay::mods_from_replay(Some(&replay::replay_mods(&a)))));
    put("ghosting", json!(input::suggest_ghost_safe(&["Space"])));
    let lanes = ["ArrowLeft", "KeyF", "KeyD", "q"].map(|key| input::lane_for_key(&binds, &extra, key));
    put("lanes", json!(lanes));
    put("preload", json!(hit_sound_pool::hit_sound_preload_list(setting)));
    let bpm = settings::approach_seconds(map.bpm, scroll, c::ScrollMode::Bpm);
    put("approach", json!([bpm, settings::approach_seconds(map.bpm, scroll, c::ScrollMode::Constant)]));
    put("window", json!(settings::reaction_window_ms(bpm, rate - 0.3)));
    put(
        "gain",
        json!([
            settings::music_gain(seconds, f64::from(combo % 130)),
            settings::sfx_gain(f64::from(combo % 100), seconds)
        ]),
    );
    put("stored", serde_json::from_str(&stored.stored()).expect("the settings are no JSON"));
    Value::Object(out)
}

#[test]
fn every_state_is_the_typescript_engines() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/traces.jsonl");
    let named = std::env::var("TRACES").unwrap_or_else(|_| file.display().to_string());
    let dump: Option<i64> = std::env::var("SLICE_DUMP").ok().and_then(|seed| seed.parse().ok());
    let (mut games, mut acts, mut failed) = (0, 0, Vec::new());
    for file in named.split(':') {
        let open = std::fs::File::open(file).unwrap_or_else(|error| panic!("{file}: {error}"));
        for line in BufReader::new(open).lines() {
            let line = line.expect("a line");
            let game: Value = serde_json::from_str(&line).expect("a run");
            let seed = game["seed"].as_i64().expect("seed");
            if dump.is_some_and(|dump| dump != seed) {
                continue;
            }
            let calls = game["acts"].as_array().expect("acts");
            let mut played = Played::new(&game["start"]);
            games += 1;
            for (i, call) in calls.iter().enumerate() {
                let act = &call[0];
                let after = match act.get("pure") {
                    Some(p) => pure(&played.map, p),
                    None => played.act(act),
                };
                let mut text = String::new();
                canonical(&after, &mut text);
                let expected = call[1].as_u64().expect("hash") as u32;
                // The trace asks for the chart itself at a run's last updates too.
                let got = hash(&text) == expected || whole_matches(&played, act, after, expected);
                if !got {
                    if dump.is_some() {
                        println!("DUMP {i} {text}");
                    }
                    failed.push(format!("seed {seed}, call {i} of {}: {act}", calls.len()));
                    break;
                }
                acts += 1;
            }
        }
    }
    println!("{games} runs, {acts} calls: every state is the TypeScript engine's ({} runs differ)", failed.len());
    assert!(failed.is_empty(), "{}", failed[..failed.len().min(20)].join("\n"));
    assert!(games > 0);
}

/// An `update` whose state the trace took with the chart in it.
fn whole_matches(played: &Played, act: &Value, mut after: Value, expected: u32) -> bool {
    if act.get("update").is_none() {
        return false;
    }
    after["slices"] = value(played.engine.slices());
    let mut text = String::new();
    canonical(&after, &mut text);
    hash(&text) == expected
}

/// The tables typed in `constants.rs` are the TypeScript's (`data/rules.json`).
#[test]
fn the_tables_are_the_typescripts() {
    let rules: Value = serde_json::from_str(include_str!("../data/rules.json")).expect("rules");
    let same = |name: &str, of: &dyn Fn(HitResult) -> Value| {
        for (word, expected) in rules[name].as_object().expect("a table") {
            let result: HitResult = read(&json!(word));
            let mut a = String::new();
            let mut b = String::new();
            canonical(&of(result), &mut a);
            canonical(expected, &mut b);
            assert_eq!(a, b, "{name}.{word}");
        }
    };
    same("windows", &|r| json!(c::hit_window(r)));
    same("points", &|r| json!(c::hit_points(r)));
    same("weights", &|r| json!(c::accuracy_weights(r)));
    same("health", &|r| json!(c::health_delta(r)));
    same("colors", &|r| json!(c::judgement_color(r)));
    for d in c::DIFFICULTIES {
        assert_eq!(rules["difficulties"][d.word()].as_f64(), Some(c::difficulty_multiplier(d)));
    }
    use c::bonus as b;
    let bonuses = json!({
        "sRandom": b::S_RANDOM, "invisible": b::INVISIBLE, "bombs": b::BOMBS, "switching": b::SWITCHING,
        "spin": b::SPIN, "strictTiming": b::STRICT_TIMING, "oneTrack": b::ONE_TRACK, "healthGauge": b::HEALTH_GAUGE,
        "perfectionist": b::PERFECTIONIST,
    });
    assert_eq!(rules["bonuses"], bonuses);
    assert_eq!(rules["order"], value(&c::JUDGEMENT_ORDER));
    let grades: Vec<Value> = c::GRADE_THRESHOLDS.iter().map(|(g, min)| json!({ "grade": g, "min": min })).collect();
    let (mut a, mut b) = (String::new(), String::new());
    canonical(&Value::Array(grades), &mut a);
    canonical(&rules["grades"], &mut b);
    assert_eq!(a, b);
    for (quant, color) in rules["quants"].as_object().expect("quants") {
        assert_eq!(c::quant_color(quant.parse().expect("a number")), color.as_str());
    }
    assert_eq!(rules["modifiers"], value(&modifiers::DEFAULT_MODIFIERS));
}

/// `useSubmitScore`'s guards, which no trace reaches: once for a run, never unranked, a replay for a stored best alone.
#[test]
fn a_run_is_sent_once() {
    let run = RunSummary {
        song_id: "s".into(),
        score: 10.0,
        max_combo: 1,
        accuracy: 1.0,
        modifiers: modifiers::DEFAULT_MODIFIERS,
        multiplayer: false,
        practice_aids: false,
        run_token: None,
        notes_resolved: Some(1),
        timing: None,
        song_title: None,
        duration_sec: None,
        chart_id: None,
        cleared: None,
        missed_note_ms: None,
        note_count: None,
        replay: Some(replay::Replay { track: "s".into(), ..replay::Replay::default() }),
    };
    let mut submitter = Submitter::default();
    assert!(submitter.consider(&run));
    assert!(!submitter.consider(&run));
    assert!(submitter.answered(200, r#"{"isNewBest":true,"previousBest":null}"#).is_some());
    assert_eq!(submitter.result.status, SubmitStatus::Ok);
    let better = RunSummary { score: 11.0, ..run.clone() };
    assert!(submitter.consider(&better));
    assert!(submitter.answered(200, r#"{"isNewBest":true,"stored":false}"#).is_none());
    assert!(submitter.consider(&run));
    assert!(submitter.answered(422, r#"{"ranked":false}"#).is_none());
    assert_eq!(submitter.result.status, SubmitStatus::Unranked);
    assert!(!submitter.consider(&RunSummary { practice_aids: true, ..better }));
    assert_eq!(submitter.result.status, SubmitStatus::Unranked);
    assert!(!submitter.consider(&RunSummary { score: 0.0, ..run }));
    let body = value(&submitter_body());
    assert!(body.get("replay").is_none() && body.get("practiceAids").is_none() && body.get("runToken").is_none());
}

fn submitter_body() -> RunSummary {
    let settings = Settings::default();
    let run = RunState { status: GameStatus::Finished, song_id: "s".into(), ..RunState::default() };
    run_summary(&run, &settings, false, None).expect("a finished run")
}
