//! `lib/rmhmusic/learn/input/keyboard-map.ts`: the home row is the white keys (A..K is C4..C5), the row above the
//! black ones. By `KeyboardEvent.code`, the place on the keyboard, so any layout works.

/// The velocity a computer key strikes with.
pub const KEY_VELOCITY: f64 = 0.8;
/// The lowest and highest notes the computer keys play before any octave shift.
pub const KEYS_LOW: i32 = 60;
pub const KEYS_HIGH: i32 = 72;

const CODES: [&str; 13] =
    ["KeyA", "KeyW", "KeyS", "KeyE", "KeyD", "KeyF", "KeyT", "KeyG", "KeyY", "KeyH", "KeyU", "KeyJ", "KeyK"];

/// The note of a key, shifted by whole octaves; none for another key or past 0..127 (never clamped: a wrong pitch
/// would still sound plausible).
pub fn key_to_midi(code: &str, octave_shift: i32) -> Option<i32> {
    let at = CODES.iter().position(|c| *c == code)?;
    let midi = octave_shift.checked_mul(12)?.checked_add(KEYS_LOW + at as i32)?;
    (0..=127).contains(&midi).then_some(midi)
}

pub fn in_keys_range(midi: i32) -> bool {
    (KEYS_LOW..=KEYS_HIGH).contains(&midi)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_home_row_plays_c4_to_c5() {
        let notes: Vec<_> = CODES.iter().map(|c| key_to_midi(c, 0).unwrap()).collect();
        assert_eq!(notes, (60..=72).collect::<Vec<_>>());
        for code in ["KeyQ", "Space", "", "toString"] {
            assert_eq!(key_to_midi(code, 0), None);
        }
    }

    #[test]
    fn octaves() {
        assert_eq!(key_to_midi("KeyA", 1), Some(72));
        assert_eq!(key_to_midi("KeyA", -1), Some(48));
        assert_eq!(key_to_midi("KeyQ", 1), None);
        assert_eq!(key_to_midi("KeyK", 5), None);
        assert_eq!(key_to_midi("KeyA", -6), None);
        assert_eq!(key_to_midi("KeyA", 10), None);
        assert_eq!(key_to_midi("KeyA", i32::MAX), None);
        assert_eq!(key_to_midi("KeyA", 5), Some(120));
        assert_eq!(key_to_midi("KeyK", 4), Some(120));
        assert_eq!(key_to_midi("KeyA", -5), Some(0));
    }

    #[test]
    fn range_agrees_with_the_keys() {
        for midi in 30..90 {
            assert_eq!(in_keys_range(midi), CODES.iter().any(|c| key_to_midi(c, 0) == Some(midi)), "{midi}");
        }
    }
}
