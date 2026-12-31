//! `lib/rmhmusic/score/melody.ts`: from a member's score to the song the play-along reads.

use super::schema::{Event, Kind, NoteHead, ScoreDoc};
use crate::engine::songs::notation::SongNote;
use crate::engine::songs::score::{Song, SongKey};

/// Quarter-note beats an event lasts: dots add half, then a quarter; a tuplet scales by normal/actual.
pub fn event_beats(e: &Event) -> f64 {
    let dotted = e.dur.beats() * (2.0 - 2f64.powi(-e.dots));
    match e.tuplet {
        Some(t) => (dotted * f64::from(t.normal)) / f64::from(t.actual),
        None => dotted,
    }
}

/// The written pitch of a head, MIDI (60 = middle C).
pub fn head_midi(h: &NoteHead) -> i32 {
    12 * (h.pitch.octave + 1) + h.pitch.letter.pc() + h.pitch.alter
}

/// Key signature by number of sharps (positive) or flats (negative).
pub fn key_of_fifths(fifths: i32) -> SongKey {
    use SongKey::*;
    let keys = [Cb, Gb, Db, Ab, Eb, Bb, F, C, G, D, A, E, B, FSharp, CSharp];
    usize::try_from(fifths + 7).ok().and_then(|i| keys.get(i).copied()).unwrap_or(C)
}

pub fn score_to_song(doc: &ScoreDoc, id: &str, title: &str, composer: &str) -> Option<Song> {
    let mut bars: Vec<Vec<SongNote>> = Vec::new();
    let mut rest = 0.0;
    // The note still open to a tie: its bar, its place and the pitch the next note must carry to join it.
    let mut open: Option<(usize, usize, i32)> = None;
    let mut total = 0;
    for measure in &doc.measures {
        bars.push(Vec::new());
        for ev in &measure.events {
            let beats = event_beats(ev);
            if ev.kind == Kind::Rest {
                rest += beats;
                open = None;
                continue;
            }
            let Some(top) = ev.heads.iter().reduce(|a, b| if head_midi(b) > head_midi(a) { b } else { a }) else {
                continue;
            };
            let midi = head_midi(top);
            if let Some((bar, at, held)) = open
                && held == midi
                && ev.heads.iter().any(|h| head_midi(h) == midi)
            {
                bars[bar][at].beats += beats;
                if !top.tied() {
                    open = None;
                }
                continue;
            }
            let note = SongNote {
                letter: top.pitch.letter,
                alter: top.pitch.alter,
                octave: top.pitch.octave,
                pitch: midi,
                beats,
                rest_before: (rest > 0.0).then_some(rest),
            };
            rest = 0.0;
            let bar = bars.len() - 1;
            bars[bar].push(note);
            total += 1;
            open = top.tied().then_some((bar, bars[bar].len() - 1, midi));
        }
    }
    if total == 0 {
        return None;
    }
    let meta = &doc.meta;
    Some(Song {
        id: id.to_owned(),
        title: title.to_owned(),
        composer: composer.to_owned(),
        key: key_of_fifths(meta.fifths),
        beats_per_bar: f64::from(meta.beats * 4) / f64::from(meta.beat_type),
        bpm: f64::from(meta.bpm),
        pickup: meta.pickup,
        bars,
    })
}
