//! `scoring/pitch.ts`: how close a played note is to the one asked for, in cents.

pub const SPOT_ON_CENTS: f64 = 10.0;
pub const MISS_CENTS: f64 = 100.0;
pub const A_LITTLE_CENTS: f64 = 50.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayedPitch {
    pub midi: f64,
    /// The microphone's deviation from `midi`; None for exact sources.
    pub cents: Option<f64>,
}

/// Signed error in cents: negative is flat.
pub fn cents_off(target_midi: f64, played: PlayedPitch) -> f64 {
    let cents = played.cents.filter(|c| c.is_finite()).unwrap_or(0.0);
    (played.midi - target_midi) * 100.0 + cents
}

/// 0..100 for how close `played` is.
pub fn pitch_points(target_midi: f64, played: PlayedPitch) -> f64 {
    if !target_midi.is_finite() || !played.midi.is_finite() {
        return 0.0;
    }
    let off = cents_off(target_midi, played).abs();
    if off <= SPOT_ON_CENTS {
        return 100.0;
    }
    if off >= MISS_CENTS {
        return 0.0;
    }
    (MISS_CENTS - off) / (MISS_CENTS - SPOT_ON_CENTS) * 100.0
}

kit::names!(PitchVerdictKind {
    SpotOn = "spot-on",
    ALittleFlat = "a-little-flat",
    ALittleSharp = "a-little-sharp",
    Flat = "flat",
    Sharp = "sharp",
    Octave = "octave",
    Wrong = "wrong",
});

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PitchVerdict {
    pub kind: PitchVerdictKind,
    /// The semitone nearest to what was played.
    pub heard: f64,
}

pub fn pitch_verdict(target_midi: f64, played: PlayedPitch) -> PitchVerdict {
    use PitchVerdictKind as K;
    let off = cents_off(target_midi, played);
    let heard = (target_midi + off / 100.0 + 0.5).floor();
    let size = off.abs();
    let kind = if size <= SPOT_ON_CENTS {
        K::SpotOn
    } else if size < MISS_CENTS {
        match (size <= A_LITTLE_CENTS, off < 0.0) {
            (true, true) => K::ALittleFlat,
            (true, false) => K::ALittleSharp,
            (false, true) => K::Flat,
            (false, false) => K::Sharp,
        }
    } else {
        let apart = heard - target_midi;
        if apart != 0.0 && apart % 12.0 == 0.0 { K::Octave } else { K::Wrong }
    };
    PitchVerdict { kind, heard }
}
