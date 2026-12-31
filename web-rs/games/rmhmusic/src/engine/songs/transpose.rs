//! `songs/transpose.ts`: a song moved into a singer's range, respelled by letter.

use super::notation::{Letter, SongNote};
use super::score::{Song, SongKey, Version};
use crate::engine::learn::schemas::{Instrument, VoiceRange};
use crate::engine::voice::written_range;

/// Each key's tonic: its letter and pitch class.
fn tonic(key: SongKey) -> (Letter, i32) {
    use Letter as L;
    use SongKey::*;
    match key {
        C => (L::C, 0),
        G => (L::G, 7),
        D => (L::D, 2),
        A => (L::A, 9),
        F => (L::F, 5),
        Bb => (L::B, 10),
        Eb => (L::E, 3),
        E => (L::E, 4),
        B => (L::B, 11),
        Ab => (L::A, 8),
        FSharp => (L::F, 6),
        Db => (L::D, 1),
        CSharp => (L::C, 1),
        Gb => (L::G, 6),
        Cb => (L::C, 11),
    }
}

/// The keys a song may be moved into.
const TARGET_KEYS: [SongKey; 7] =
    [SongKey::C, SongKey::G, SongKey::D, SongKey::A, SongKey::F, SongKey::Bb, SongKey::Eb];

/// The version a learner reads a song in.
pub fn version_for(instrument: Instrument, range: Option<VoiceRange>) -> Version {
    match instrument {
        Instrument::Guitar => Version::Guitar,
        Instrument::Voice => match range {
            Some(VoiceRange::Tenor) => Version::VoiceTenor,
            Some(VoiceRange::Bass) => Version::VoiceBass,
            _ => Version::VoiceTreble,
        },
        _ => Version::Piano,
    }
}

/// The song moved by `semitones`, respelled in its new key, or None.
pub fn transpose_song(song: &Song, semitones: i32) -> Option<Song> {
    if semitones == 0 {
        return Some(song.clone());
    }
    let from = tonic(song.key);
    let key = TARGET_KEYS.into_iter().find(|&k| tonic(k).1 == (from.1 + semitones).rem_euclid(12))?;
    let letter_steps = (tonic(key).0 as i32 - from.0 as i32).rem_euclid(7);
    // Steps on the staff: the letter difference in the direction (and octave) of the semitones.
    let mut steps = letter_steps;
    let mut best = f64::INFINITY;
    for m in -4..=4 {
        let d = letter_steps + 7 * m;
        let err = (f64::from(d * 12) / 7.0 - f64::from(semitones)).abs();
        if err < best {
            best = err;
            steps = d;
        }
    }
    let mut bars = Vec::new();
    for bar in &song.bars {
        let mut out = Vec::new();
        for n in bar {
            let index = n.letter as i32 + 7 * n.octave + steps;
            let letter = Letter::ALL[index.rem_euclid(7) as usize];
            let octave = index.div_euclid(7);
            let pitch = n.pitch + semitones;
            let alter = pitch - (12 * (octave + 1) + letter.pc());
            if !(-1..=1).contains(&alter) {
                return None;
            }
            out.push(SongNote { letter, octave, pitch, alter, ..*n });
        }
        bars.push(out);
    }
    Some(Song { key, bars, ..song.clone() })
}

/// The song as a singer of `range` reads it, and how far the page moved.
pub fn song_for_range(song: &Song, range: VoiceRange) -> (Song, i32) {
    let (lo, hi) = written_range(range);
    let pitches = || song.bars.iter().flatten().map(|n| n.pitch);
    let (min, max) = (pitches().min(), pitches().max());
    let (Some(min), Some(max)) = (min, max) else { return (song.clone(), 0) };
    let mut shifts: Vec<i32> = (-24..=24).filter(|t| min + t >= lo && max + t <= hi).collect();
    shifts.sort_by_key(|&a| (i32::from(a % 12 != 0), a.abs(), a));
    for t in shifts {
        if let Some(moved) = transpose_song(song, t) {
            return (moved, t);
        }
    }
    (song.clone(), 0)
}
