//! `theory/fretboard.ts`: the guitar's fretboard in standard tuning. Strings are low to high, 0 = the low E.

/// Open strings, low to high: E2 A2 D3 G3 B3 E4.
pub const STANDARD_TUNING: [i32; 6] = [40, 45, 50, 55, 59, 64];
pub const STRING_COUNT: i32 = 6;
pub const FIRST_FRETS: i32 = 5;
pub const MAX_FRET: i32 = 24;
pub const WRITTEN_OCTAVE_UP: i32 = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FretPosition {
    pub string: i32,
    pub fret: i32,
}

pub fn is_position(string: i32, fret: i32) -> bool {
    (0..STRING_COUNT).contains(&string) && (0..=MAX_FRET).contains(&fret)
}

/// The pitch a position sounds; None for a place that is not on the board.
pub fn fret_midi(string: i32, fret: i32) -> Option<i32> {
    is_position(string, fret).then(|| STANDARD_TUNING[string as usize] + fret)
}

/// Every position in frets 0 to `max_fret` that sounds `midi`, low string first.
pub fn positions_of(midi: i32, max_fret: i32) -> Vec<FretPosition> {
    if max_fret < 0 {
        return Vec::new();
    }
    let top = max_fret.min(MAX_FRET);
    (0..STRING_COUNT)
        .filter_map(|string| {
            let fret = midi - STANDARD_TUNING[string as usize];
            (0..=top).contains(&fret).then_some(FretPosition { string, fret })
        })
        .collect()
}

pub fn written_midi(sounding: i32) -> i32 {
    sounding + WRITTEN_OCTAVE_UP
}

/// The guitarist's number for a string index: index 5 (high E) is string 1.
pub fn string_number(index: i32) -> i32 {
    STRING_COUNT - index
}

/// The natural notes some position in frets 0 to `max_fret` sounds, lowest first.
pub fn naturals_in_frets(max_fret: i32) -> Vec<i32> {
    let low = STANDARD_TUNING[0];
    let high = STANDARD_TUNING[5] + max_fret.max(0);
    (low..=high)
        .filter(|&m| [0, 2, 4, 5, 7, 9, 11].contains(&(m % 12)) && !positions_of(m, max_fret).is_empty())
        .collect()
}
