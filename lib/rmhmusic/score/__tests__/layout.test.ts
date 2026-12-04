import { describe, expect, it } from 'vitest';
import { cursorRect, deriveTab, eventAt, layoutScore, soundingShift, STAFF_BLOCK_H } from '../layout';
import type { Duration, ScoreDoc, ScoreEvent } from '../schema';

const META: ScoreDoc['meta'] = {
  fifths: 0,
  beats: 4,
  beatType: 4,
  bpm: 90,
  pickup: 0,
  tuning: [40, 45, 50, 55, 59, 64],
  capo: 0,
  clef: 'treble',
  display: 'staff',
};
const N = (dur: Duration = 'q'): ScoreEvent => ({
  kind: 'note',
  heads: [{ pitch: { letter: 'C', alter: 0, octave: 4 } }],
  dur,
  dots: 0,
});
const bar = (n = 4) => ({ events: Array.from({ length: n }, () => N()) });
const doc = (measures: number, display: ScoreDoc['meta']['display'] = 'staff', n = 4): ScoreDoc => ({
  v: 1,
  meta: { ...META, display },
  measures: Array.from({ length: measures }, () => bar(n)),
});

describe('layoutScore', () => {
  it('puts one measure in one system', () => {
    const l = layoutScore(doc(1), 600);
    expect(l.systems).toHaveLength(1);
    expect(l.systems[0]!.measures.map((m) => m.index)).toEqual([0]);
  });

  it('wraps measures into more systems as the width shrinks', () => {
    const wide = layoutScore(doc(8), 1200).systems.length;
    const narrow = layoutScore(doc(8), 390).systems.length;
    expect(narrow).toBeGreaterThan(wide);
    expect(narrow).toBeGreaterThan(2);
  });

  it('keeps every measure exactly once, in order', () => {
    const l = layoutScore(doc(9), 500);
    expect(l.systems.flatMap((s) => s.measures.map((m) => m.index))).toEqual([0, 1, 2, 3, 4, 5, 6, 7, 8]);
  });

  it('boxes every event, inside the width, left to right within a measure', () => {
    const d = doc(5, 'staff', 3);
    const l = layoutScore(d, 520);
    expect(l.eventBoxes).toHaveLength(15);
    for (const b of l.eventBoxes) {
      expect(b.x).toBeGreaterThanOrEqual(0);
      expect(b.x + b.w).toBeLessThanOrEqual(l.width);
    }
    for (let m = 0; m < 5; m++) {
      const xs = l.eventBoxes.filter((b) => b.measure === m).map((b) => b.x);
      expect(xs).toEqual([...xs].sort((a, b) => a - b));
    }
  });

  it('fills the width of a system that is not the last', () => {
    const l = layoutScore(doc(10), 500);
    const first = l.systems[0]!;
    const end = first.measures.at(-1)!;
    expect(end.x + end.width).toBeGreaterThan(500 - 20);
  });

  it('gives a longer note more room than a shorter one in the same measure', () => {
    const d: ScoreDoc = { ...doc(1), measures: [{ events: [N('h'), N('8'), N('8')] }] };
    const boxes = layoutScore(d, 600).eventBoxes;
    expect(boxes[0]!.w).toBeGreaterThan(boxes[1]!.w);
  });

  it('is taller for tab and for both than for the staff alone', () => {
    const staff = layoutScore(doc(1, 'staff'), 600).height;
    const tab = layoutScore(doc(1, 'tab'), 600).height;
    const both = layoutScore(doc(1, 'both'), 600).height;
    expect(both).toBeGreaterThan(staff);
    expect(both).toBeGreaterThan(tab);
    expect(staff).toBe(STAFF_BLOCK_H);
  });

  it('marks where the staff and the tab sit', () => {
    const s = layoutScore(doc(1, 'both'), 600).systems[0]!;
    expect(s.staffTop).not.toBeNull();
    expect(s.tabTop).toBeGreaterThan(s.staffTop!);
    expect(layoutScore(doc(1, 'staff'), 600).systems[0]!.tabTop).toBeNull();
    expect(layoutScore(doc(1, 'tab'), 600).systems[0]!.staffTop).toBeNull();
  });

  it('survives a very narrow width and an empty measure', () => {
    const d: ScoreDoc = { ...doc(1), measures: [{ events: [] }, { events: [] }] };
    const l = layoutScore(d, 50);
    expect(l.systems.length).toBeGreaterThan(0);
    expect(l.eventBoxes).toEqual([]);
  });
});

describe('eventAt', () => {
  it('finds the event under a point, and null off the score', () => {
    const l = layoutScore(doc(2), 500);
    const b = l.eventBoxes[5]!;
    expect(eventAt(l, b.x + 1, b.y + 1)).toMatchObject({ measure: b.measure, event: b.event });
    expect(eventAt(l, -5, -5)).toBeNull();
  });
});

describe('cursorRect', () => {
  it('covers the selected event’s box', () => {
    const d = doc(2);
    const l = layoutScore(d, 500);
    const b = l.eventBoxes.find((x) => x.measure === 0 && x.event === 1)!;
    expect(cursorRect(l, d, { measure: 0, event: 1 })).toEqual({ x: b.x, y: b.y, w: b.w, h: b.h, caret: false });
  });

  it('is a thin caret after the last event of a measure', () => {
    const d = doc(1);
    const l = layoutScore(d, 500);
    const last = l.eventBoxes.find((x) => x.event === 3)!;
    const r = cursorRect(l, d, { measure: 0, event: 4 })!;
    expect(r.caret).toBe(true);
    expect(r.x).toBeCloseTo(last.x + last.w);
  });

  it('sits at the start of an empty measure, and is null for a measure that is not there', () => {
    const d: ScoreDoc = { ...doc(1), measures: [{ events: [] }] };
    const l = layoutScore(d, 500);
    expect(cursorRect(l, d, { measure: 0, event: 0 })?.caret).toBe(true);
    expect(cursorRect(l, d, { measure: 3, event: 0 })).toBeNull();
  });
});

describe('deriveTab', () => {
  const head = (letter: 'E' | 'A' | 'C', octave: number) => ({ pitch: { letter, alter: 0 as const, octave } });

  it('uses the stored fret when there is one', () => {
    expect(deriveTab({ ...head('E', 2), tab: { string: 3, fret: 9 } }, META.tuning, 0)).toEqual({ string: 3, fret: 9 });
  });

  it('finds the lowest fret: the open low E is string 6 fret 0', () => {
    expect(deriveTab(head('E', 2), META.tuning, 0)).toEqual({ string: 6, fret: 0 });
  });

  it('reads a treble8 head as written an octave above the strings: written E3 is the open low E', () => {
    expect(soundingShift('treble8')).toBe(-12);
    expect(soundingShift('treble')).toBe(0);
    expect(deriveTab(head('E', 3), META.tuning, 0, soundingShift('treble8'))).toEqual({ string: 6, fret: 0 });
  });

  it('counts the capo', () => {
    expect(deriveTab(head('A', 2), META.tuning, 5)).toEqual({ string: 6, fret: 0 });
  });

  it('gives null for a pitch the strings cannot reach', () => {
    expect(deriveTab(head('C', 0), META.tuning, 0)).toBeNull();
  });
});
