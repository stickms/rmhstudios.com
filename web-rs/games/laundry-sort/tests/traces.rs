//! The engine is the TypeScript one, cloth included: `pnpm games:traces laundry-sort 400` plays that many rounds in
//! both. A round is too large to be given back as a state, so the file is read here and not by `kit::trace`.

use std::io::{BufRead, BufReader};
use std::path::Path;

use laundry_sort::engine::data::{Difficulty, RULES};
use laundry_sort::engine::round::{Round, What};
use laundry_sort::engine::solver::{Ray, State};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
struct Start {
    seed: u32,
    seconds: i32,
    difficulty: Difficulty,
    untimed: bool,
}

type Place = [i32; 3];

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Act {
    grab: Option<Place>,
    aim: Option<Place>,
    #[serde(default)]
    open: bool,
    #[serde(default)]
    finish: bool,
    frames: i32,
    each: i32,
}

#[derive(Deserialize)]
struct Played {
    seed: i64,
    start: Start,
    acts: Vec<(Act, u32)>,
    end: Value,
}

fn ray_to(at: Place) -> Ray {
    let from = RULES.camera.position;
    let way = [0, 1, 2].map(|a| f64::from(at[a]) / 1000.0 - from[a]);
    let length = (way[0] * way[0] + way[1] * way[1] + way[2] * way[2]).sqrt();
    Ray { from, way: way.map(|v| v / length) }
}

fn mix(h: u32, word: u32) -> u32 {
    (h ^ word).wrapping_mul(0x0100_0193)
}

fn state(round: &Round) -> Value {
    let stats = &round.stats;
    let events = round.events.iter().map(|event| {
        let what = match event.what {
            What::Sorted => "sorted",
            What::Wrong => "wrong",
            What::Missed => "missed",
        };
        json!([what, event.garment, event.bin, event.points, event.combo])
    });
    let garments = round.world.garments.iter().map(|garment| {
        let bits = garment.pos.iter().chain(&garment.vel).fold(0x811c_9dc5, |h, v| mix(h, v.to_bits()));
        let state = match garment.state {
            State::Falling => "falling",
            State::Sorted => "sorted",
            State::Missed => "missed",
        };
        json!([garment.id, garment.kind.word(), garment.color, state, bits, round.world.holds(garment.id)])
    });
    json!({
        "stats": {
            "score": stats.score, "combo": stats.combo, "bestCombo": stats.best_combo, "sorted": stats.sorted,
            "wrong": stats.wrong, "missed": stats.missed,
        },
        "finished": round.finished,
        "events": events.collect::<Vec<_>>(),
        "garments": garments.collect::<Vec<_>>(),
    })
}

#[test]
fn every_point_of_the_cloth_is_the_typescript_engines() {
    let kept = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/traces.jsonl");
    let named = std::env::var("TRACES").unwrap_or_else(|_| kept.display().to_string());
    let threads = named.split(':').map(str::to_owned).map(|file| std::thread::spawn(move || repeat(&file)));
    let threads = threads.collect::<Vec<_>>();
    let mut all = [0; 5];
    for thread in threads {
        let some = thread.join().expect("a file that repeats");
        for (all, some) in all.iter_mut().zip(some) {
            *all += some;
        }
    }
    let [rounds, acts, ticks, sorted, others] = all;
    println!(
        "{rounds} rounds, {acts} acts, {ticks} frames, {sorted} sorted, {others} missed or in a wrong bin: every score \
         and every point of the cloth is the TypeScript engine's, to the last bit"
    );
    assert!(rounds > 0 && sorted > 0 && others > 0);
}

fn repeat(file: &str) -> [i32; 5] {
    let mut all = [0; 5];
    let open = std::fs::File::open(file).unwrap_or_else(|error| panic!("{file}: {error}"));
    for line in BufReader::new(open).lines() {
        let line = line.unwrap_or_else(|error| panic!("{file}: {error}"));
        let Played { seed, start, acts, end } = serde_json::from_str(&line).unwrap_or_else(|e| panic!("{file}: {e}"));
        let mut round = Round::new(start.seed, start.seconds, start.difficulty, start.untimed);
        for (i, (act, expected)) in acts.iter().enumerate() {
            if let Some(at) = act.grab {
                round.grab(&ray_to(at));
            }
            if let Some(at) = act.aim {
                round.world.aim(&ray_to(at));
            }
            if act.open {
                round.world.release();
            }
            if act.finish {
                round.finish();
            }
            for _ in 0..act.frames {
                if !round.finished {
                    round.advance(f64::from(act.each) / 1e6);
                    all[2] += 1;
                }
            }
            let now = state(&round);
            let got = now.to_string().bytes().fold(0x811c_9dc5, |h, b| mix(h, u32::from(b)));
            let last = i + 1 == acts.len();
            assert!(
                got == *expected,
                "seed {seed}, act {i} of {}: {act:?}\n Rust {now}\n{}",
                acts.len(),
                if last { format!(" TypeScript {end}") } else { String::new() }
            );
            all[1] += 1;
        }
        assert!(round.finished, "seed {seed} goes on");
        all[0] += 1;
        all[3] += round.stats.sorted;
        all[4] += round.stats.wrong + round.stats.missed;
    }
    all
}
