//! The pure core held to the TypeScript: `trace/core.ts` writes what it answers to `data/core.jsonl`.

use std::collections::BTreeMap;

use rmhmusic::engine::content::{decks, path, practice, rhythm_patterns, routing, today};
use rmhmusic::engine::learn::schemas::{Instrument, VoiceRange};
use rmhmusic::engine::learn::{
    calibration, ear_review, grand_staff_layout as grand, interval_review, keyboard_layout, landmarks,
    live_staff_layout, miss, staff_card_layout as card,
};
use rmhmusic::engine::scoring::{onsets, pitch, stars, timing};
use rmhmusic::engine::srs::schedule::{self, CardState, Grade};
use rmhmusic::engine::srs::{insights, items};
use rmhmusic::engine::theory::clef::{Clef, clef_step, ledger_steps};
use rmhmusic::engine::theory::{
    chords, fretboard, intervals, key_signatures as keys, rhythm, scales, staff_intervals as si,
};
use serde_json::{Value, json};

fn int(v: &Value) -> i32 {
    v.as_f64().expect("a number") as i32
}
fn float(v: &Value) -> f64 {
    v.as_f64().expect("a number")
}
fn text(v: &Value) -> &str {
    v.as_str().expect("a text")
}
fn list(v: &Value) -> &[Value] {
    v.as_array().expect("a list")
}
fn floats(v: &Value) -> Vec<f64> {
    list(v).iter().map(float).collect()
}
fn clef(v: &Value) -> Clef {
    Clef::parse(text(v)).expect("a clef")
}
fn rows(v: &Value) -> Vec<practice::CardRow> {
    serde_json::from_value(v.clone()).expect("rows")
}
fn instrument(v: &Value) -> Instrument {
    Instrument::parse(text(v)).expect("an instrument")
}
fn rng(seed: &Value) -> impl FnMut() -> f64 {
    let mut state = int(seed);
    move || kit::js::mulberry32(&mut state)
}
fn note(n: si::IntervalNote) -> [i32; 2] {
    [n.written, n.accidental]
}
fn state_out(s: &CardState) -> Value {
    json!([s.due, s.stability, s.difficulty, s.reps, s.lapses, s.last])
}

fn answer(f: &str, given: &[Value], want: &Value) -> Value {
    let g = |i: usize| &given[i];
    match f {
        "intervalOf" => json!(intervals::interval_of(float(g(0)), float(g(1))).map(|n| n.word())),
        "clefSteps" => json!((36..85).map(|m| clef_step(clef(g(0)), m)).collect::<Vec<_>>()),
        "ledgerSteps" => json!((-30..31).map(ledger_steps).collect::<Vec<_>>()),
        "positionsOf" => {
            json!(fretboard::positions_of(int(g(0)), int(g(1))).iter().map(|p| [p.string, p.fret]).collect::<Vec<_>>())
        }
        "naturalsInFrets" => json!(fretboard::naturals_in_frets(int(g(0)))),
        "scale" => {
            let kind = [scales::ScaleKind::Major, scales::ScaleKind::NaturalMinor, scales::ScaleKind::HarmonicMinor]
                .into_iter()
                .find(|k| k.word() == text(g(1)))
                .expect("a kind");
            let tonic = scales::parse_note(text(g(0))).expect("a note");
            json!(scales::scale_run(tonic, kind).into_iter().map(scales::note_glyphs).collect::<Vec<_>>())
        }
        "key" => {
            let mode = if text(g(1)) == "major" { keys::KeyMode::Major } else { keys::KeyMode::Minor };
            let key = keys::Key { tonic: scales::parse_note(text(g(0))).expect("a note"), mode };
            let sig = keys::key_signature(key);
            json!({
                "id": keys::key_id(key),
                "accidental": sig.accidental.map(|a| a.word()),
                "count": sig.count,
                "letters": keys::signature_letters(sig).iter().map(|l| l.word()).collect::<Vec<_>>(),
                "treble": keys::signature_positions(sig, Clef::Treble),
                "bass": keys::signature_positions(sig, Clef::Bass),
                "relative": keys::key_id(keys::relative_key(key)),
            })
        }
        "chord" => {
            let notes: Vec<i32> = list(g(0)).iter().map(int).collect();
            let root = (!g(1).is_null()).then(|| int(g(1)));
            json!({
                "quality": chords::chord_quality(&notes).map(|q| q.word()),
                "inversion": chords::inversion_of(&notes, root),
                "attempt": chords::is_chord_attempt(&notes),
            })
        }
        "triad" => {
            let quality = chords::ChordQuality::parse(text(g(1))).expect("a quality");
            let spelled = chords::spell_triad(scales::parse_note(text(g(0))).expect("a note"), quality);
            json!([
                spelled.iter().map(|&n| scales::note_glyphs(n)).collect::<Vec<_>>(),
                chords::has_double_accidental(&spelled)
            ])
        }
        "rhythm" => {
            let p = &rhythm_patterns::rhythm_reading_patterns(text(g(0))).expect("a lesson")[int(g(1)) as usize];
            json!({
                "problem": rhythm::pattern_problem(p).is_some(),
                "sounds": rhythm::sound_events(p).iter().map(|e| json!([e.start, e.end, e.notes])).collect::<Vec<_>>(),
                "onsets": rhythm::onset_times_ms(p, 72.0, 100.0),
                "beams": rhythm::beam_groups(p),
                "words": rhythm::describe_bar(p).iter().map(|w| json!([w.value.word(), w.dotted, w.rest, w.count, w.tied])).collect::<Vec<_>>(),
            })
        }
        "spellings" => {
            let direction = if text(g(2)) == "up" { si::IntervalDirection::Up } else { si::IntervalDirection::Down };
            let all =
                si::spellings(clef(g(0)), si::StaffIntervalName::parse(text(g(1))).expect("a name"), direction, true);
            let first: Vec<_> = all
                .iter()
                .take(4)
                .map(|s| [s.first.written, s.first.accidental, s.second.written, s.second.accidental])
                .collect();
            json!([all.len(), first])
        }
        "implied" => {
            let name = si::StaffIntervalName::parse(text(g(1))).expect("a name");
            let direction = if text(g(2)) == "up" { si::IntervalDirection::Up } else { si::IntervalDirection::Down };
            let at = |v: &Value| si::IntervalNote { written: int(&v[0]), accidental: int(&v[1]) };
            let q =
                si::IntervalQuestion { clef: clef(g(0)), first: at(g(3)), second: at(g(4)), direction, answer: name };
            let said = si::StaffIntervalName::parse(text(g(5))).expect("a name");
            json!({
                "second": note(si::implied_second(&q, said)),
                "miss": si::describe_interval_miss(name, said)
                    .map(|m| json!({ "unit": m.unit.word(), "n": m.n, "wider": m.wider })),
            })
        }
        "tap" => {
            let t = timing::tap_score(&floats(g(0)), &floats(g(1)), float(g(2)));
            json!({ "score": t.score, "hits": t.hits, "early": t.early, "late": t.late })
        }
        "onset" => {
            let o = onsets::onset_score(&floats(g(0)), &floats(g(1)), float(g(2)), None);
            json!({
                "score": o.score,
                "notes": o.notes.iter().map(|n| json!([n.state.word(), n.offset_ms, n.points])).collect::<Vec<_>>(),
                "counts": [o.hits, o.early, o.late, o.missed],
                "extras": o.extras,
            })
        }
        "latency" => json!(timing::effective_latency_ms(float(g(0)))),
        "pitch" => {
            let played = pitch::PlayedPitch { midi: float(g(1)), cents: Some(float(g(2))) };
            let v = pitch::pitch_verdict(float(g(0)), played);
            json!({ "kind": v.kind.word(), "heard": v.heard, "points": pitch::pitch_points(float(g(0)), played) })
        }
        "stars" => {
            let points = floats(g(2));
            let mean = stars::score_from_points(&points);
            json!([stars::score_from(float(g(0)), float(g(1))), mean, stars::stars_for(mean)])
        }
        "fsrs" => {
            let retention = float(g(0));
            let mut state: Option<CardState> = None;
            json!(
                list(want)
                    .iter()
                    .map(|step| {
                        let (grade, now, later) =
                            (Grade::parse(text(&step[0])).expect("a grade"), float(&step[1]), float(&step[2]));
                        // The first step's `now` is when the card was new.
                        let before = state.unwrap_or_else(|| schedule::new_card(now));
                        let after = schedule::review(&before, grade, now, retention);
                        state = Some(after);
                        json!([
                            grade.word(),
                            now,
                            later,
                            state_out(&after),
                            schedule::recall_chance(&after, later),
                            schedule::is_due(&after, later)
                        ])
                    })
                    .collect::<Vec<_>>()
            )
        }
        "deck" => {
            let cards = decks::deck_cards(decks::deck(text(g(0))).expect("a deck"));
            json!(
                cards
                    .iter()
                    .map(|c| json!([c.id, c.midi, c.written, c.accidental, c.key.map(|k| k.word())]))
                    .collect::<Vec<_>>()
            )
        }
        "session" => {
            let deck = decks::deck(text(g(0))).expect("a deck");
            let cards = decks::build_session(deck, int(g(2)) as usize, &mut rng(g(1)));
            json!(cards.into_iter().map(|c| c.id).collect::<Vec<_>>())
        }
        "item" => {
            let id = text(g(0));
            use insights::ItemLabel as L;
            let label = insights::describe_item(id).map(|label| match label {
                L::Staff { clef, name, key: None } => json!({ "kind": "staff", "clef": clef.word(), "name": name }),
                L::Staff { clef, name, key: Some(key) } => {
                    json!({ "kind": "staff", "clef": clef.word(), "name": name, "key": key })
                }
                L::StaffInterval { direction, name } => {
                    json!({ "kind": "staff-interval", "direction": direction.word(), "name": name.word() })
                }
                L::EarInterval { name } => json!({ "kind": "ear-interval", "name": name.word() }),
                L::EarChord { name } => json!({ "kind": "ear-chord", "name": name.word() }),
                L::SprintNote { clef, name } => json!({ "kind": "sprint-note", "clef": clef.word(), "name": name }),
                L::SprintChord { clef, root, quality } => {
                    json!({ "kind": "sprint-chord", "clef": clef.word(), "root": root, "quality": quality.word() })
                }
            });
            json!({ "family": items::item_family(id).map(|f| f.word()), "label": label })
        }
        "practice" => {
            const NOW: f64 = 1_778_414_400_000.0;
            let some = rows(g(0));
            let range = g(2).as_str().and_then(VoiceRange::parse);
            let completed: Vec<String> = list(g(3)).iter().map(|v| text(v).to_string()).collect();
            let remembered: Vec<practice::RememberedCard> = some
                .iter()
                .map(|r| practice::RememberedCard { card_id: r.card_id.clone(), state: practice::state_from_row(r) })
                .collect();
            let decks = practice::practice_decks(instrument(g(1)), range, &completed);
            let left = practice::new_cards_left(&some, NOW, float(g(4)));
            let dealt = practice::build_practice_session(&remembered, &decks, NOW, &mut rng(g(5)), 10, Some(left));
            let progress: Vec<practice::ProgressRow> = completed
                .iter()
                .map(|id| practice::ProgressRow { lesson_id: id.clone(), completed_at: Some("x".into()) })
                .collect();
            json!({
                "decks": decks.iter().map(|d| d.id).collect::<Vec<_>>(),
                "left": left,
                "dealt": dealt.into_iter().map(|c| c.id).collect::<Vec<_>>(),
                "weak": practice::build_weak_session(&remembered, NOW, 5).into_iter().map(|c| c.id).collect::<Vec<_>>(),
                "available": practice::practice_available(&some, &progress, NOW, instrument(g(1)), range, Some(float(g(4)))),
            })
        }
        "today" => {
            const NOW: f64 = 1_778_414_400_000.0;
            let some = rows(g(0));
            let i = insights::build_insights(&some, NOW, NOW + 40_000_000.0, insights::INSIGHT_LIST);
            let lists = |l: &insights::ByFamily<Vec<insights::Strength>>| {
                [&l.staff, &l.interval, &l.ear, &l.sprint]
                    .map(|x| x.iter().map(|s| json!([s.card_id, s.recall])).collect::<Vec<_>>())
            };
            let counts = |c: insights::FamilyCounts| json!({ "reviewed": c.reviewed, "dueNow": c.due_now, "dueToday": c.due_today, "dueWeek": c.due_week });
            let t = today::build_today(&some, NOW, float(g(1)), instrument(g(2)));
            let f = &i.families;
            json!({
                "counts": [counts(f.staff), counts(f.interval), counts(f.ear), counts(f.sprint)],
                "weakest": lists(&i.weakest),
                "strongest": lists(&i.strongest),
                "totalDue": t.total_due,
                "newLeft": t.new_left,
                "ear": t.ear,
                "interval": t.interval,
                "sprint": t.sprint,
            })
        }
        "ear" => {
            const NOW: f64 = 1_778_414_400_000.0;
            let kind =
                if text(g(1)) == "interval" { ear_review::EarKind::Interval } else { ear_review::EarKind::Chord };
            let pool: Vec<ear_review::EarName> =
                list(g(2)).iter().map(|n| ear_review::EarName::parse(kind, text(n)).expect("a name")).collect();
            let questions = ear_review::build_ear_session(kind, &pool, &rows(g(0)), NOW, 7, &mut rng(g(3)));
            json!(questions.iter().map(|q| json!([q.answer.word(), q.notes])).collect::<Vec<_>>())
        }
        "interval" => {
            const NOW: f64 = 1_778_414_400_000.0;
            let lesson = si::staff_interval_lesson(text(g(1))).expect("a lesson");
            let questions = interval_review::build_interval_session(&lesson, &rows(g(0)), NOW, 8, &mut rng(g(2)));
            // How they were answered is the case's own.
            let given = list(&want["given"]);
            let answered: Vec<_> = questions
                .iter()
                .zip(given)
                .map(|(&card, a)| interval_review::IntervalAnswered {
                    card,
                    right: a[0].as_bool().expect("right"),
                    ms: a[1].as_f64(),
                })
                .collect();
            json!({
                "questions": questions.iter().map(|q| json!([
                    q.clef.word(), q.first.written, q.first.accidental, q.second.written, q.second.accidental,
                    q.direction.word(), q.answer.word()
                ])).collect::<Vec<_>>(),
                "given": given,
                "reviews": interval_review::interval_reviews(&answered).iter().map(|r| json!([r.card_id, r.grade.word()])).collect::<Vec<_>>(),
            })
        }
        "path" => json!(
            path::path_for(instrument(g(0)))
                .iter()
                .flat_map(|u| u.lessons.iter().map(move |l| json!([
                    u.id.0,
                    l.id.0,
                    l.title.0,
                    routing::is_playable(Some(l)),
                    path::needs_voice_range(path::get_lesson(l.id.0))
                ])))
                .collect::<Vec<_>>()
        ),
        "miss" => {
            let a = g(1);
            let said = match text(&a["kind"]) {
                "letter" => miss::MissAnswer::Letter {
                    letter: text(&a["letter"]).chars().next().expect("a letter"),
                    accidental: int(&a["accidental"]),
                },
                "midi" => miss::MissAnswer::Midi { midi: int(&a["midi"]) },
                _ => miss::MissAnswer::PitchClass { pc: int(&a["pc"]) },
            };
            let options = miss::MissOptions { written: None, spell: Some(int(g(2))) };
            json!(miss::describe_miss(int(g(0)), said, options).map(|m| json!({
                "midi": m.midi, "written": m.written, "accidental": m.accidental, "name": m.name, "steps": m.steps,
                "direction": m.direction.word(), "sameLetter": m.same_letter, "letterOnly": m.letter_only
            })))
        }
        "landmarks" => json!(
            (36..76)
                .map(|m| landmarks::landmark_hint(clef(g(0)), m))
                .map(|h| json!([h.landmark.id.word(), h.direction.word(), h.steps]))
                .collect::<Vec<_>>()
        ),
        "live" => {
            let l = live_staff_layout::live_staff_layout(int(g(1)), clef(g(0)));
            let label = l.label.map(|b| json!([b.text, b.x, b.y, b.bounds.x1]));
            json!([l.step, l.note_y, l.ledger_ys, l.sharp, l.ottava, label])
        }
        "grand" => {
            let l = grand::grand_staff_layout(clef(g(0)), int(g(1)));
            json!([l.step, l.note_y, l.ledger_ys, l.stem.x, l.stem.y1, l.stem.y2])
        }
        "card" => {
            let l = card::card_layout(clef(g(0)), int(g(1)), card::CARD_LOW_MIN_STEP);
            json!([l.step, l.note_y, l.ledger_ys, l.stem.x, l.stem.y1, l.stem.y2])
        }
        "glyph" => {
            let glyph = card::clef_glyph(clef(g(0)));
            json!([glyph.path, glyph.dots.iter().map(|d| [d.cx, d.cy, d.r]).collect::<Vec<_>>()])
        }
        "keysig" => {
            let key = rmhmusic::engine::content::spelling::KEY_CARD_KEYS
                .into_iter()
                .find(|k| k.word() == text(g(1)))
                .expect("a key");
            json!(
                card::key_signature_layout(clef(g(0)), key)
                    .iter()
                    .map(|s| json!([s.kind.word(), s.x, s.y]))
                    .collect::<Vec<_>>()
            )
        }
        "brace" => json!(*grand::GRAND_BRACE_PATH),
        "spots" => json!(
            (-4..13)
                .map(|step| {
                    use grand::StaffSpot as S;
                    match grand::staff_spot(step) {
                        S::Line { n } => json!({ "kind": "line", "n": n }),
                        S::Space { n } => json!({ "kind": "space", "n": n }),
                        S::LedgerLine { side, n } => json!({ "kind": "ledger-line", "side": side.word(), "n": n }),
                        S::LedgerSpace { side, n } => json!({ "kind": "ledger-space", "side": side.word(), "n": n }),
                    }
                })
                .collect::<Vec<_>>()
        ),
        "sheet" => {
            let notes: Vec<card::SheetNote> =
                list(g(1)).iter().map(|n| card::SheetNote { written: int(&n[0]), accidental: int(&n[1]) }).collect();
            let arrangement = if text(g(2)) == "bar" { card::Arrangement::Bar } else { card::Arrangement::Chord };
            let now = g(3).as_u64().map(|n| n as usize);
            let l = card::sheet_layout(clef(g(0)), &notes, arrangement, now, card::CARD_MIN_STEP);
            json!({
                "heads": l.heads.iter().map(|h| json!([h.x, h.y, h.step])).collect::<Vec<_>>(),
                "accidentals": l.accidentals.iter().map(|a| json!([a.x, a.y, a.kind.word()])).collect::<Vec<_>>(),
                "ledgers": l.ledgers.iter().enumerate().map(|(n, &x)| card::sheet_ledger_line(x, n)).collect::<Vec<_>>(),
                "stems": l.stems.iter().map(|s| [s.x, s.y1, s.y2]).collect::<Vec<_>>(),
                "now": l.now.map(|(x, y)| [x, y]),
            })
        }
        "pencil" => {
            let (x, y, i) = (float(g(0)), float(g(1)), int(g(2)));
            json!([
                card::ruled_line(i % 5, 4.0, x),
                card::ledger_line(y, i as usize, x),
                card::sharp_path(x, y),
                card::flat_path(x, y),
                card::now_mark_path(x, y)
            ])
        }
        "keyboard" => {
            let midi = int(g(0));
            json!([
                keyboard_layout::octave_showing(midi, 4, 7),
                keyboard_layout::octave_showing(midi, 4, 14),
                keyboard_layout::white_keys_for(f64::from(midi) * 9.5)
            ])
        }
        "median" => json!(calibration::median_offset(&floats(g(0)), &floats(g(1)))),
        other => panic!("no such case: {other}"),
    }
}

/// Equal, with numbers as close as the last bits of a power or a logarithm.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => {
            let (a, b) = (a.as_f64().unwrap_or(f64::NAN), b.as_f64().unwrap_or(f64::NAN));
            (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0)
        }
        (Value::Array(a), Value::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b)),
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len() && a.iter().all(|(k, v)| b.get(k).is_some_and(|w| same(v, w)))
        }
        _ => a == b,
    }
}

#[test]
fn the_same_answers_as_the_typescript() {
    let all = include_str!("data/core.jsonl");
    let mut wrong: BTreeMap<String, (usize, String)> = BTreeMap::new();
    let mut cases = 0;
    for line in all.lines() {
        let case: Value = serde_json::from_str(line).expect("a case");
        let (f, given, want) = (text(&case[0]), list(&case[1]), &case[2]);
        cases += 1;
        let got = answer(f, given, want);
        if !same(&got, want) {
            let entry = wrong.entry(f.to_string()).or_insert_with(|| {
                let shorten = |v: &Value| v.to_string().chars().take(400).collect::<String>();
                (0, format!("given {}\n  script {}\n  rust   {}", shorten(&case[1]), shorten(want), shorten(&got)))
            });
            entry.0 += 1;
        }
    }
    for (f, (n, first)) in &wrong {
        eprintln!("{f}: {n} differ; the first:\n  {first}\n");
    }
    let differ: usize = wrong.values().map(|w| w.0).sum();
    assert!(differ == 0, "{differ} of {cases} cases differ");
    assert!(cases > 1000);
}
