//! `lib/rmhmusic/learn/pitch/notes.ts`: between frequencies, MIDI numbers and note names (A4 = 440 Hz).

const A4_FREQ: f64 = 440.0;
const A4_MIDI: f64 = 69.0;

const SHARP_NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
const FLAT_NAMES: [&str; 12] = ["C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B"];

/// Fractional MIDI note number for a frequency in Hz (440 Hz is 69).
pub fn freq_to_midi(freq: f64) -> f64 {
    A4_MIDI + 12.0 * (freq / A4_FREQ).log2()
}

/// Frequency in Hz for a (possibly fractional) MIDI note number.
pub fn midi_to_freq(midi: f64) -> f64 {
    A4_FREQ * 2f64.powf((midi - A4_MIDI) / 12.0)
}

/// Scientific pitch name for a MIDI note (60 is "C4"); `flats` spells accidentals as flats.
pub fn midi_to_name(midi: f64, flats: bool) -> String {
    let rounded = kit::js::round(midi);
    let names = if flats { FLAT_NAMES } else { SHARP_NAMES };
    format!("{}{}", names[rounded.rem_euclid(12) as usize], rounded.div_euclid(12) - 1)
}

/// MIDI note number for a name like "C4", "F#3" or "Db4".
pub fn name_to_midi(name: &str) -> Option<i32> {
    let mut chars = name.trim().chars();
    let semitone = match chars.next()?.to_ascii_uppercase() {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let rest = chars.as_str();
    let (shift, octave) = match rest.as_bytes().first() {
        Some(b'#') => (1, &rest[1..]),
        Some(b'b') => (-1, &rest[1..]),
        _ => (0, rest),
    };
    let digits = octave.strip_prefix('-').unwrap_or(octave);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((octave.parse::<i32>().ok()?.checked_add(1))?.checked_mul(12)? + semitone + shift)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Nearest {
    pub midi: i32,
    pub name: String,
    /// How far off, -50 to 50.
    pub cents: f64,
}

/// The nearest equal-tempered note to `freq`.
pub fn nearest_note(freq: f64) -> Nearest {
    let exact = freq_to_midi(freq);
    let midi = kit::js::round(exact);
    Nearest { midi, name: midi_to_name(f64::from(midi), false), cents: (exact - f64::from(midi)) * 100.0 }
}

/// Signed distance in cents from `a` up to `b` (440 to 880 is 1200).
pub fn cents_between(a: f64, b: f64) -> f64 {
    1200.0 * (b / a).log2()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_back() {
        assert_eq!(midi_to_name(60.0, false), "C4");
        assert_eq!(midi_to_name(61.0, true), "Db4");
        assert_eq!(name_to_midi("F#3"), Some(54));
        assert_eq!(name_to_midi(" db4 "), Some(61));
        assert_eq!(name_to_midi("H4"), None);
        assert_eq!(name_to_midi("C"), None);
        assert_eq!(nearest_note(440.0).midi, 69);
    }
}
