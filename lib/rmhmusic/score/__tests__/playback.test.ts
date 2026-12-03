import { describe, expect, it } from 'vitest';
import { blankScore } from '../blank';
import { beatMs, buildTimeline, indexOfEvent, measureRange, totalBeats } from '../playback';
import type { Duration, NoteHead, ScoreDoc, ScoreEvent } from '../schema';

const H = (letter: NoteHead['pitch']['letter'], octave: number, tie = false): NoteHead => ({
  pitch: { letter, alter: 0, octave },
  ...(tie ? { tieNext: true } : {}),
});
const N = (dur: Duration, ...heads: NoteHead[]): ScoreEvent => ({ kind: 'note', heads, dur, dots: 0 });
const R = (dur: Duration): ScoreEvent => ({ kind: 'rest', dur, dots: 0 });
const doc = (...bars: ScoreEvent[][]): ScoreDoc => ({
  ...blankScore('piano'),
  measures: bars.map((events) => ({ events })),
});

describe('buildTimeline', () => {
  it('puts an entry per event at its beat, rests included', () => {
    const tl = buildTimeline(doc([N('q', H('C', 4)), R('q'), N('h', H('E', 4))]));
    expect(tl.map((t) => [t.atBeat, t.beats, t.notes.map((n) => n.midi)])).toEqual([
      [0, 1, [60]],
      [1, 1, []],
      [2, 2, [64]],
    ]);
    expect(totalBeats(tl)).toBe(4);
  });

  it('starts every head of a chord together', () => {
    const tl = buildTimeline(doc([N('q', H('C', 4), H('E', 4), H('G', 4))]));
    expect(tl[0]!.notes.map((n) => n.midi)).toEqual([60, 64, 67]);
  });

  it('counts dots and tuplets in the beats', () => {
    const d = doc([
      { kind: 'note', heads: [H('C', 4)], dur: 'q', dots: 1 },
      { kind: 'note', heads: [H('D', 4)], dur: '8', dots: 0, tuplet: { actual: 3, normal: 2 } },
    ]);
    const tl = buildTimeline(d);
    expect(tl[0]!.beats).toBe(1.5);
    expect(tl[1]!.atBeat).toBe(1.5);
    expect(tl[1]!.beats).toBeCloseTo(1 / 3);
  });

  it('sounds a tied note once for the whole tie, also across a barline', () => {
    const tl = buildTimeline(
      doc([N('q', H('C', 4)), N('q', H('G', 4)), N('h', H('E', 4, true))], [N('q', H('E', 4)), N('q', H('A', 4))]),
    );
    expect(tl).toHaveLength(5);
    expect(tl[2]!.notes).toEqual([{ midi: 64, beats: 3 }]);
    expect(tl[3]!.notes).toEqual([]);
    expect(tl[3]!.beats).toBe(1);
    expect(tl[4]!.notes.map((n) => n.midi)).toEqual([69]);
  });

  it('follows a tie through several notes', () => {
    const tl = buildTimeline(doc([N('q', H('C', 4, true)), N('q', H('C', 4, true)), N('q', H('C', 4))]));
    expect(tl[0]!.notes).toEqual([{ midi: 60, beats: 3 }]);
    expect(tl[1]!.notes).toEqual([]);
    expect(tl[2]!.notes).toEqual([]);
  });

  it('does not tie to a different pitch or across a rest', () => {
    const a = buildTimeline(doc([N('q', H('C', 4, true)), N('q', H('D', 4))]));
    expect(a[1]!.notes).toEqual([{ midi: 62, beats: 1 }]);
    const b = buildTimeline(doc([N('q', H('C', 4, true)), R('q'), N('q', H('C', 4))]));
    expect(b[2]!.notes).toEqual([{ midi: 60, beats: 1 }]);
  });

  it('keeps the other heads of a chord sounding when only one is tied', () => {
    const tl = buildTimeline(doc([N('q', H('C', 4, true), H('E', 4)), N('q', H('C', 4), H('G', 4))]));
    expect(tl[0]!.notes).toEqual([
      { midi: 60, beats: 2 },
      { midi: 64, beats: 1 },
    ]);
    expect(tl[1]!.notes).toEqual([{ midi: 67, beats: 1 }]);
  });

  it('sounds a treble8 score an octave below its written pitch', () => {
    const d = { ...doc([N('q', H('E', 4))]), meta: { ...blankScore('guitar').meta, clef: 'treble8' as const } };
    expect(buildTimeline(d)[0]!.notes[0]!.midi).toBe(52);
  });

  it('is empty for an empty score', () => {
    expect(buildTimeline(doc([]))).toEqual([]);
    expect(totalBeats([])).toBe(0);
  });
});

describe('beatMs', () => {
  it('turns tempo into milliseconds and scales only the time', () => {
    expect(beatMs(120)).toBe(500);
    expect(beatMs(120, 0.5)).toBe(1000);
    expect(beatMs(60, 2)).toBe(500);
  });
});

describe('indexOfEvent and measureRange', () => {
  const tl = buildTimeline(doc([N('q', H('C', 4)), N('q', H('D', 4))], [], [N('w', H('E', 4))]));
  it('finds an event’s entry, or the next one when the measure is empty', () => {
    expect(indexOfEvent(tl, 0, 1)).toBe(1);
    expect(indexOfEvent(tl, 1, 0)).toBe(2);
    expect(indexOfEvent(tl, 5, 0)).toBe(-1);
  });
  it('gives a measure’s entries as a range, or null', () => {
    expect(measureRange(tl, 0)).toEqual({ from: 0, to: 1 });
    expect(measureRange(tl, 2)).toEqual({ from: 2, to: 2 });
    expect(measureRange(tl, 1)).toBeNull();
  });
});
