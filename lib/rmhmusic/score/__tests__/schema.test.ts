import { describe, expect, it } from 'vitest';
import { scoreDocSchema, type ScoreDoc } from '../schema';

const doc = (over: Partial<ScoreDoc> = {}): unknown => ({
  v: 1,
  meta: {
    fifths: 0,
    beats: 4,
    beatType: 4,
    bpm: 100,
    pickup: 0,
    tuning: [40, 45, 50, 55, 59, 64],
    capo: 0,
    clef: 'treble8',
    display: 'both',
  },
  measures: [
    {
      events: [
        {
          kind: 'note',
          heads: [{ pitch: { letter: 'E', alter: 0, octave: 4 }, tab: { string: 1, fret: 0 } }],
          dur: 'q',
          dots: 0,
        },
        { kind: 'rest', dur: 'h', dots: 1 },
      ],
    },
  ],
  ...over,
});

describe('scoreDocSchema', () => {
  it('accepts a minimal valid score', () => {
    expect(scoreDocSchema.safeParse(doc()).success).toBe(true);
  });
  it('rejects an unknown version', () => {
    expect(scoreDocSchema.safeParse(doc({ v: 2 as 1 })).success).toBe(false);
  });
  it('rejects more than 400 measures', () => {
    const measures = Array.from({ length: 401 }, () => ({ events: [] }));
    expect(scoreDocSchema.safeParse(doc({ measures })).success).toBe(false);
    expect(scoreDocSchema.safeParse(doc({ measures: measures.slice(1) })).success).toBe(true);
  });
  it('rejects a fret past 30 and an unknown duration', () => {
    const bad = doc() as ScoreDoc;
    const head = { pitch: { letter: 'E', alter: 0, octave: 4 }, tab: { string: 1, fret: 31 } } as const;
    expect(
      scoreDocSchema.safeParse({ ...bad, measures: [{ events: [{ kind: 'note', heads: [head], dur: 'q', dots: 0 }] }] })
        .success,
    ).toBe(false);
    expect(
      scoreDocSchema.safeParse({ ...bad, measures: [{ events: [{ kind: 'rest', dur: '128', dots: 0 }] }] }).success,
    ).toBe(false);
  });
  it('rejects unknown keys', () => {
    expect(scoreDocSchema.safeParse({ ...(doc() as object), extra: 1 }).success).toBe(false);
  });
});
