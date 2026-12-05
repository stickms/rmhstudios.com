/**
 * From a member's score to the song the play-along reads. Pure.
 *
 * The play-along follows one line of single notes (`Song`, then `notesOf`). The adapter takes the highest
 * head of every note event as that line, joins tied notes into one longer note, and turns rests into a gap
 * before the next note (`SongNote.restBefore`). A score with no notes at all has no line: `null`, and the
 * song screen shows it without play-along.
 */
import { LETTER_PC, type SongNote } from '@/lib/rmhmusic/learn/songs/notation';
import type { Song, SongKey } from '@/lib/rmhmusic/learn/songs/score';
import type { Duration, NoteHead, ScoreDoc, ScoreEvent } from './schema';

const BASE_BEATS: Record<Duration, number> = {
  w: 4,
  h: 2,
  q: 1,
  '8': 0.5,
  '16': 0.25,
  '32': 0.125,
  '64': 0.0625,
};

/** Quarter-note beats an event lasts: dots add half, then a quarter; a tuplet scales by normal/actual. */
export function eventBeats(e: Pick<ScoreEvent, 'dur' | 'dots' | 'tuplet'>): number {
  const dotted = BASE_BEATS[e.dur] * (2 - 2 ** -e.dots);
  return e.tuplet ? (dotted * e.tuplet.normal) / e.tuplet.actual : dotted;
}

/** The written pitch of a head, MIDI (60 = middle C). */
export function headMidi(h: NoteHead): number {
  return 12 * (h.pitch.octave + 1) + LETTER_PC[h.pitch.letter] + h.pitch.alter;
}

/** Key signature by number of sharps (positive) or flats (negative). */
const KEY_BY_FIFTHS: Record<number, SongKey> = {
  0: 'C',
  1: 'G',
  2: 'D',
  3: 'A',
  4: 'E',
  5: 'B',
  6: 'F#',
  7: 'C#',
  '-1': 'F',
  '-2': 'Bb',
  '-3': 'Eb',
  '-4': 'Ab',
  '-5': 'Db',
  '-6': 'Gb',
  '-7': 'Cb',
};

export function keyOfFifths(fifths: number): SongKey {
  return KEY_BY_FIFTHS[fifths] ?? 'C';
}

export function scoreToSong(doc: ScoreDoc, info: { id: string; title: string; composer: string }): Song | null {
  const bars: SongNote[][] = [];
  let rest = 0;
  /** The note still open to a tie: where it is and the pitch the next note must carry to join it. */
  let open: { note: SongNote; midi: number } | null = null;
  let total = 0;

  for (const measure of doc.measures) {
    const bar: SongNote[] = [];
    bars.push(bar);
    for (const ev of measure.events) {
      const beats = eventBeats(ev);
      if (ev.kind === 'rest') {
        rest += beats;
        open = null;
        continue;
      }
      const top = ev.heads.reduce((a, b) => (headMidi(b) > headMidi(a) ? b : a));
      const midi = headMidi(top);
      if (open && open.midi === midi && ev.heads.some((h) => headMidi(h) === midi)) {
        open.note.beats += beats;
        if (!top.tieNext) open = null;
        continue;
      }
      const note: SongNote = {
        letter: top.pitch.letter,
        alter: top.pitch.alter,
        octave: top.pitch.octave,
        pitch: midi,
        beats,
        ...(rest > 0 ? { restBefore: rest } : {}),
      };
      rest = 0;
      bar.push(note);
      total++;
      open = top.tieNext ? { note, midi } : null;
    }
  }
  if (total === 0) return null;
  const { meta } = doc;
  return {
    id: info.id,
    title: info.title,
    composer: info.composer,
    key: keyOfFifths(meta.fifths),
    beatsPerBar: (meta.beats * 4) / meta.beatType,
    bpm: meta.bpm,
    pickup: meta.pickup,
    bars,
  };
}
