//! The analyser against the TypeScript's: the same signals, the same charts, to the last bit (`beatmap.ts` makes
//! `beatmap.json`).

use serde_json::Value;
use slice_it::engine::beatmap::{GenerateOptions, generate_beatmap};

/// name, sample rate, channels, seconds, BPM, drift, loudness, BPM hint.
type Case = (&'static str, u32, u32, f64, f64, f64, f64, f64);
const CASES: [Case; 4] = [
    ("drums and bass", 48000, 2, 24.0, 128.0, 0.0, 1.0, 64.0),
    ("a drifting band", 44100, 1, 20.0, 97.0, 0.08, 0.5, 0.0),
    ("noise", 8000, 1, 6.0, 150.0, 0.0, 0.001, 0.0),
    ("too short", 22050, 1, 0.5, 120.0, 0.0, 1.0, 0.0),
];

fn synth(rate: u32, channels: u32, seconds: f64, bpm: f64, drift: f64, gain: f64) -> Vec<Vec<f32>> {
    let rate = f64::from(rate);
    let length = (rate * seconds).floor() as usize;
    let mut mono = vec![0.0f64; length];
    let mut state = 7u32;
    let mut hit = |at: f64, long: f64, hz: f64, level: f64, noise: f64, held: bool| {
        let from = (at * rate).floor() as usize;
        let count = (long * rate).floor() as usize;
        for (i, sample) in mono.iter_mut().skip(from).take(count).enumerate() {
            let phase = (i as f64 * hz) / rate;
            let wave = if phase - phase.floor() < 0.5 { 1.0 } else { -1.0 };
            let left = 1.0 - i as f64 / count as f64;
            let shape = if held { 1.0 } else { left * left };
            state = (state * 75 + 74) % 65537;
            let random = f64::from(state) / 65537.0 - 0.5;
            *sample += level * shape * (wave * (1.0 - noise) + random * 2.0 * noise);
        }
    };
    let mut beat = 60.0 / bpm;
    let (mut k, mut at) = (0, 0.2);
    while at < seconds {
        if k % 2 == 0 {
            hit(at, 0.15, 60.0, 0.8, 0.0, false);
        } else {
            hit(at, 0.12, 190.0, 0.5, 0.7, false);
        }
        if k % 3 != 0 {
            hit(at + beat / 2.0, 0.04, 5000.0, 0.25, 0.9, false);
        }
        if k % 7 == 3 {
            hit(at + (beat * 3.0) / 4.0, 0.04, 5000.0, 0.2, 0.9, false);
        }
        if k % 8 == 0 {
            hit(at, beat * 3.0, 82.0, 0.3, 0.0, true);
        }
        if k % 16 >= 8 && k % 4 == 1 {
            hit(at, beat * 2.0, 660.0, 0.2, 0.0, true);
        }
        at += beat;
        beat *= if k % 24 < 12 { 1.0 + drift / 12.0 } else { 1.0 - drift / 12.0 };
        k += 1;
    }
    (0..channels).map(|c| mono.iter().map(|v| (v * gain * if c > 0 { 0.6 } else { 1.0 }) as f32).collect()).collect()
}

fn eat(hash: &mut u32, text: &str) {
    for byte in text.bytes() {
        *hash = (*hash ^ u32::from(byte)).wrapping_mul(0x0100_0193);
    }
}

fn walk(hash: &mut u32, value: &Value) {
    match value {
        Value::Number(n) => eat(hash, &format!("n{:016x}", (n.as_f64().unwrap_or(f64::NAN) + 0.0).to_bits())),
        Value::Array(all) => {
            eat(hash, "[");
            all.iter().for_each(|v| walk(hash, v));
            eat(hash, "]");
        }
        Value::Object(all) => {
            eat(hash, "{");
            let mut keys: Vec<&String> = all.keys().collect();
            keys.sort();
            for key in keys {
                eat(hash, key);
                walk(hash, &all[key]);
            }
            eat(hash, "}");
        }
        Value::String(text) => eat(hash, &format!("string:{text}")),
        Value::Bool(yes) => eat(hash, &format!("boolean:{yes}")),
        Value::Null => eat(hash, "object:null"),
    }
}

#[test]
fn makes_the_charts_the_typescript_makes() {
    let want: Value = serde_json::from_str(include_str!("beatmap.json")).expect("beatmap.json");
    for (i, (name, rate, channels, seconds, bpm, drift, gain, hint)) in CASES.into_iter().enumerate() {
        let options = GenerateOptions {
            id: format!("case {name}"),
            name: name.into(),
            artist: "A".into(),
            bpm_hint: (hint > 0.0).then_some(hint),
        };
        let samples = synth(rate, channels, seconds, bpm, drift, gain);
        let map = serde_json::to_value(generate_beatmap(&samples, f64::from(rate), options)).expect("a chart");
        let want = &want[i];
        assert_eq!(want["name"], name);
        assert_eq!(map["bpm"].as_f64(), want["bpm"].as_f64(), "{name}: BPM");
        assert_eq!(map["tempoConfidence"].as_f64(), want["confidence"].as_f64(), "{name}: confidence");
        for tier in ["easy", "normal", "hard", "expert"] {
            assert_eq!(map["noteCounts"][tier].as_u64(), want["noteCounts"][tier].as_u64(), "{name}: {tier}");
        }
        let mut hash = 0x811c_9dc5;
        walk(&mut hash, &map);
        assert_eq!(format!("{hash:08x}"), want["hash"].as_str().unwrap_or_default(), "{name}");
    }
}
