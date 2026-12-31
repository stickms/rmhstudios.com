//! `learn/landmarks.ts`: reading from an anchor note.

use crate::engine::theory::clef::{Clef, clef_step};

kit::names!(LandmarkId {
    TrebleMiddleC = "treble-middle-c",
    TrebleG = "treble-g",
    TrebleC = "treble-c",
    TrebleF = "treble-f",
    BassG = "bass-g",
    BassC = "bass-c",
    BassF = "bass-f",
    BassMiddleC = "bass-middle-c",
});

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Landmark {
    pub id: LandmarkId,
    pub clef: Clef,
    pub midi: i32,
}

/// Each clef's anchors, lowest first.
pub fn landmarks(clef: Clef) -> [Landmark; 4] {
    use LandmarkId as L;
    let all = match clef {
        Clef::Treble => [(L::TrebleMiddleC, 60), (L::TrebleG, 67), (L::TrebleC, 72), (L::TrebleF, 77)],
        Clef::Bass => [(L::BassG, 43), (L::BassC, 48), (L::BassF, 53), (L::BassMiddleC, 60)],
    };
    all.map(|(id, midi)| Landmark { id, clef, midi })
}

kit::names!(Direction { On = "on", Above = "above", Below = "below" });

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LandmarkHint {
    pub landmark: Landmark,
    pub direction: Direction,
    pub steps: i32,
}

/// The anchor nearest a written natural, and the note's place from it.
pub fn landmark_hint(clef: Clef, written: i32) -> LandmarkHint {
    let step = clef_step(clef, written);
    let anchors = landmarks(clef);
    let mut best = anchors[0];
    let mut best_distance = (step - clef_step(clef, best.midi)).abs();
    for a in anchors {
        let d = (step - clef_step(clef, a.midi)).abs();
        if d < best_distance {
            best = a;
            best_distance = d;
        }
    }
    let diff = step - clef_step(clef, best.midi);
    let direction = match diff.signum() {
        0 => Direction::On,
        1 => Direction::Above,
        _ => Direction::Below,
    };
    LandmarkHint { landmark: best, direction, steps: diff.abs() }
}
