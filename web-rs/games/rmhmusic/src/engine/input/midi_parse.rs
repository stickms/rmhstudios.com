//! `lib/rmhmusic/learn/input/midi-parse.ts`: a raw MIDI message as a note, or nothing.

use super::events::{NoteEvent, Source};

pub fn parse_midi_message(data: &[u8], time: f64) -> Option<NoteEvent> {
    let &[status, note, velocity, ..] = data else { return None };
    // The high nibble is the type; the channel is ignored.
    let kind = status & 0xf0;
    if kind != 0x90 && kind != 0x80 {
        return None;
    }
    let velocity = f64::from(velocity & 0x7f) / 127.0;
    // A note-on with velocity 0 is a note-off.
    let on = kind == 0x90 && velocity > 0.0;
    Some(NoteEvent { on, midi: i32::from(note & 0x7f), velocity, time, source: Source::Midi, cents: None })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes() {
        let on = parse_midi_message(&[0x90, 60, 127], 1234.0).unwrap();
        assert_eq!((on.on, on.midi, on.velocity, on.time, on.source), (true, 60, 1.0, 1234.0, Source::Midi));
        assert_eq!(parse_midi_message(&[0x90, 60, 64], 0.0).unwrap().velocity, 64.0 / 127.0);
        let silent = parse_midi_message(&[0x90, 60, 0], 5.0).unwrap();
        assert_eq!((silent.on, silent.midi, silent.velocity), (false, 60, 0.0));
        assert!(!parse_midi_message(&[0x80, 60, 64], 5.0).unwrap().on);
        assert!(parse_midi_message(&[0x9f, 62, 64], 0.0).unwrap().on);
        assert!(!parse_midi_message(&[0x8f, 62, 64], 0.0).unwrap().on);
    }

    #[test]
    fn everything_else_is_nothing() {
        for data in
            [&[0xb0, 64, 127][..], &[0xe0, 0, 64], &[0xf8], &[0xf0, 0x7e, 0x7f, 0xf7], &[], &[0x90], &[0x90, 60]]
        {
            assert_eq!(parse_midi_message(data, 0.0), None);
        }
    }
}
