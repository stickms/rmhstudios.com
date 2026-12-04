import { describe, expect, it } from 'vitest';
import type { ScoreDoc } from '../schema';
import { tiePairs } from '../ties';

type Ev = ScoreDoc['measures'][number]['events'][number];
const note = (letter: 'C' | 'D' | 'E', tie = false, octave = 4): Ev => ({
  kind: 'note',
  heads: [{ pitch: { letter, alter: 0, octave }, ...(tie ? { tieNext: true } : {}) }],
  dur: 'q',
  dots: 0,
});
const rest: Ev = { kind: 'rest', dur: 'q', dots: 0 };
const doc = (...measures: Ev[][]): ScoreDoc => ({
  v: 1,
  meta: {
    fifths: 0,
    beats: 4,
    beatType: 4,
    bpm: 90,
    pickup: 0,
    tuning: [40, 45, 50, 55, 59, 64],
    capo: 0,
    clef: 'treble',
    display: 'staff',
  },
  measures: measures.map((events) => ({ events })),
});

describe('tiePairs', () => {
  it('ties to the next event in the same measure', () => {
    expect(tiePairs(doc([note('C', true), note('C')]))).toEqual([
      { from: { measure: 0, event: 0, head: 0 }, to: { measure: 0, event: 1, head: 0 } },
    ]);
  });

  it('ties the last event of a measure to the first of the next (over the barline)', () => {
    expect(tiePairs(doc([note('D'), note('C', true)], [note('C'), note('E')]))).toEqual([
      { from: { measure: 0, event: 1, head: 0 }, to: { measure: 1, event: 0, head: 0 } },
    ]);
  });

  it('does not tie to a different pitch, a rest, an empty measure or the end of the score', () => {
    expect(tiePairs(doc([note('C', true)], [note('D')]))).toEqual([]);
    expect(tiePairs(doc([note('C', true)], [rest, note('C')]))).toEqual([]);
    expect(tiePairs(doc([note('C', true)], []))).toEqual([]);
    expect(tiePairs(doc([note('C', true)]))).toEqual([]);
    expect(tiePairs(doc([note('C', true, 4)], [note('C', false, 5)]))).toEqual([]);
  });

  it('matches the tied head in a chord by pitch', () => {
    const chord: Ev = {
      kind: 'note',
      heads: [
        { pitch: { letter: 'C', alter: 0, octave: 4 } },
        { pitch: { letter: 'E', alter: 0, octave: 4 }, tieNext: true },
      ],
      dur: 'q',
      dots: 0,
    };
    const next: Ev = {
      kind: 'note',
      heads: [{ pitch: { letter: 'D', alter: 0, octave: 4 } }, { pitch: { letter: 'E', alter: 0, octave: 4 } }],
      dur: 'q',
      dots: 0,
    };
    expect(tiePairs(doc([chord], [next]))).toEqual([
      { from: { measure: 0, event: 0, head: 1 }, to: { measure: 1, event: 0, head: 1 } },
    ]);
  });
});
