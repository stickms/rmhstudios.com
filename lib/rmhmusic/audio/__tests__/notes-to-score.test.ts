import { describe, expect, it } from 'vitest';
import { eventBeats } from '@/lib/rmhmusic/score/melody';
import { scoreDocSchema, type ScoreEvent } from '@/lib/rmhmusic/score/schema';
import { notesToDraft, type DraftOptions, type HeardNote } from '../notes-to-score';

const O: DraftOptions = { bpm: 120, beats: 4, beatType: 4, instrument: 'piano', tuning: [40, 45, 50, 55, 59, 64] };
// At 120 bpm a quarter note is 0.5 s.
const note = (startSec: number, durSec: number, midi: number, amp = 0.8): HeardNote => ({
  startSec,
  durSec,
  midi,
  amp,
});
const sum = (events: ScoreEvent[]) => events.reduce((s, e) => s + eventBeats(e), 0);

describe('notesToDraft', () => {
  it('turns four quarter notes into one bar, validating against the score schema', () => {
    const d = notesToDraft([note(0, 0.5, 60), note(0.5, 0.5, 62), note(1, 0.5, 64), note(1.5, 0.5, 65)], O);
    expect(scoreDocSchema.safeParse(d).success).toBe(true);
    expect(d.measures).toHaveLength(1);
    expect(d.measures[0]!.events.map((e) => (e.kind === 'note' ? e.heads[0]!.pitch.letter : 'r'))).toEqual([
      'C',
      'D',
      'E',
      'F',
    ]);
    expect(sum(d.measures[0]!.events)).toBe(4);
  });

  it('starts on the first note and fills gaps with rests', () => {
    const d = notesToDraft([note(3, 0.5, 60), note(4, 0.5, 62)], O);
    const e = d.measures[0]!.events;
    expect(e[0]).toMatchObject({ kind: 'note' });
    expect(e[1]).toMatchObject({ kind: 'rest', dur: 'q' });
    expect(sum(e)).toBe(4);
  });

  it('quantises to sixteenths and every bar adds up, padded with a final rest', () => {
    const d = notesToDraft([note(0.01, 0.26, 60), note(0.27, 0.24, 62), note(1.03, 1.45, 64), note(2.6, 0.3, 65)], O);
    for (const m of d.measures) expect(sum(m.events)).toBeCloseTo(4, 6);
  });

  it('ties a long note across the barline', () => {
    const d = notesToDraft([note(1, 3, 60)], O); // starts on beat 3 of bar 1, lasts 6 beats
    expect(d.measures).toHaveLength(2);
    const first = d.measures[0]!.events.find((e) => e.kind === 'note')!;
    expect(first.kind === 'note' && first.heads[0]!.tieNext).toBe(true);
    for (const m of d.measures) expect(sum(m.events)).toBeCloseTo(4, 6);
  });

  it('groups simultaneous onsets into a chord of at most four, and cuts a note at the next onset', () => {
    const chord = [60, 64, 67, 72, 76].map((m) => note(0, 2, m));
    const d = notesToDraft([...chord, note(1, 0.5, 62)], O);
    const first = d.measures[0]!.events[0]!;
    expect(first.kind === 'note' && first.heads).toHaveLength(4);
    // The chord rang for 2 s but the next onset is at 1 s: it lasts two beats.
    expect(eventBeats(first)).toBe(2);
  });

  it('drops quiet and out-of-range notes, and an empty input is one bar of rest', () => {
    const d = notesToDraft([note(0, 0.5, 60, 0.05), note(0, 0.5, 10)], O);
    expect(d.measures).toEqual([{ events: [{ kind: 'rest', dur: 'w', dots: 0 }] }]);
  });

  it('follows the meter and the instrument', () => {
    const d = notesToDraft([note(0, 1.5, 55)], { ...O, beats: 3, instrument: 'guitar' });
    expect(d.meta).toMatchObject({ beats: 3, display: 'both', bpm: 120 });
    expect(sum(d.measures[0]!.events)).toBe(3);
  });

  it('writes guitar an octave above where it sounds, under a treble8 clef', () => {
    const guitar = notesToDraft([note(0, 0.5, 48)], { ...O, instrument: 'guitar' });
    expect(guitar.meta.clef).toBe('treble8');
    const head = guitar.measures[0]!.events[0];
    expect(head?.kind === 'note' && head.heads[0]!.pitch).toMatchObject({ letter: 'C', octave: 4 });
    // Other instruments are written where they sound.
    const piano = notesToDraft([note(0, 0.5, 48)], O);
    const p = piano.measures[0]!.events[0];
    expect(piano.meta.clef).toBe('treble');
    expect(p?.kind === 'note' && p.heads[0]!.pitch).toMatchObject({ letter: 'C', octave: 3 });
  });
});
