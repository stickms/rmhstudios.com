//! `learn/flow.ts`: the tap-the-beat lesson's tempo follows the last score. The device keeps it under [`KEY`].

/// `machines/tap-beat.ts` `BPM`, where a learner starts.
pub const START_BPM: f64 = 80.0;
pub const FLOW_MIN_BPM: f64 = 64.0;
pub const FLOW_MAX_BPM: f64 = 96.0;
pub const FLOW_STEP_BPM: f64 = 8.0;
pub const FLOW_UP_AT: f64 = 90.0;
pub const FLOW_DOWN_BELOW: f64 = 60.0;
pub const KEY: &str = "rmh-music-tap-beat-bpm";

pub fn next_tempo(bpm: f64, score: f64) -> f64 {
    let next = if score >= FLOW_UP_AT {
        bpm + FLOW_STEP_BPM
    } else if score < FLOW_DOWN_BELOW {
        bpm - FLOW_STEP_BPM
    } else {
        bpm
    };
    next.clamp(FLOW_MIN_BPM, FLOW_MAX_BPM)
}

/// The tempo the next run plays at, from what is stored (the JSON of a number).
pub fn read_tempo(stored: Option<&str>) -> f64 {
    stored
        .and_then(|text| text.trim().parse::<f64>().ok())
        .filter(|v| (FLOW_MIN_BPM..=FLOW_MAX_BPM).contains(v))
        .unwrap_or(START_BPM)
}
