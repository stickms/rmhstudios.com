//! `learn/keyboard-layout.ts`: the on-screen piano's window.

pub const MIN_WHITE_PX: f64 = 44.0;
pub const MIN_WHITE_KEYS: usize = 7;
pub const MAX_WHITE_KEYS: usize = 14;
pub const DEFAULT_OCTAVE: i32 = 4;
pub const MIN_OCTAVE: i32 = 2;
pub const MAX_OCTAVE: i32 = 6;
pub const SWIPE_MIN_PX: f64 = 40.0;
pub const BLACK_SHARE: f64 = 0.62;

pub fn white_keys_for(px: f64) -> usize {
    let n = if px.is_finite() { (px / MIN_WHITE_PX).floor() } else { 0.0 };
    n.clamp(MIN_WHITE_KEYS as f64, MAX_WHITE_KEYS as f64) as usize
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PianoKey {
    pub midi: i32,
    pub black: bool,
    pub white_before: usize,
}

/// The two octaves the window can show from `octave`'s C.
pub fn window_keys(octave: i32) -> Vec<PianoKey> {
    let first = 12 * (octave + 1);
    let mut whites = 0;
    (first..first + 24)
        .map(|midi| {
            let black = !matches!(midi.rem_euclid(12), 0 | 2 | 4 | 5 | 7 | 9 | 11);
            let key = PianoKey { midi, black, white_before: whites };
            whites += usize::from(!black);
            key
        })
        .collect()
}

pub fn in_view(key: PianoKey, whites: usize) -> bool {
    key.white_before < whites
}

pub fn clamp_octave(octave: i32) -> i32 {
    octave.clamp(MIN_OCTAVE, MAX_OCTAVE)
}

/// A swipe along the strip: -1 to lower notes, 1 to higher, 0 for none.
pub fn swipe_shift(dx: f64, dy: f64) -> i32 {
    if dx.abs() < SWIPE_MIN_PX || dx.abs() < 1.5 * dy.abs() {
        0
    } else if dx > 0.0 {
        -1
    } else {
        1
    }
}

/// The octave to open the window on so `midi` is in view, moving as little as it can.
pub fn octave_showing(midi: i32, octave: i32, whites: usize) -> i32 {
    let mut best = octave;
    let mut best_distance = i32::MAX;
    for o in MIN_OCTAVE..=MAX_OCTAVE {
        if !window_keys(o).into_iter().any(|k| k.midi == midi && in_view(k, whites)) {
            continue;
        }
        let distance = (o - octave).abs();
        if distance < best_distance {
            best = o;
            best_distance = distance;
        }
    }
    best
}
