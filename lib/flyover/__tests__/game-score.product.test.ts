/**
 * Spine Run's score (Sprint 16, 22, FR-3): the weights and their renormalisation, the time factor, each of the twelve
 * grades at its threshold and just under it, the breakdown, and the best time per surface kind.
 */
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import {
  BEST_KEY,
  breakdown,
  GRADES,
  gradeFor,
  loadBest,
  parseBest,
  saveBest,
  score,
  THRESHOLDS,
  timeFactor,
  weights,
  withBest,
  type Tally,
} from '../game/score';

const full: Tally = { nodesEaten: 0, nodesSeen: 10, wordsEaten: 0, wordsSeen: 100, jumps: 0, holes: 4 };

describe('weights', () => {
  it('weighs nodes 0.4, words 0.4 and jumps 0.2', () => {
    expect(weights(full)).toEqual({ nodes: 0.4, words: 0.4, jumps: 0.2 });
  });
  it('without holes (tier 0) drops the jumps and weighs the other two 0.5 each', () => {
    expect(weights({ ...full, holes: 0 })).toEqual({ nodes: 0.5, words: 0.5, jumps: 0 });
  });
  it('drops any term with nothing to measure and renormalises the rest to one', () => {
    const w = weights({ nodesSeen: 0, wordsSeen: 100, holes: 4 });
    expect(w.nodes).toBe(0);
    expect(w.words + w.jumps).toBeCloseTo(1, 9);
    expect(w.words).toBeCloseTo(2 / 3, 9);
    expect(weights({ nodesSeen: 0, wordsSeen: 0, holes: 0 })).toEqual({ nodes: 0, words: 0, jumps: 0 });
  });
});

describe('time factor', () => {
  it('keeps the whole score at or under par and scales a slower run down to half', () => {
    expect(timeFactor(10, 20)).toBe(1);
    expect(timeFactor(20, 20)).toBe(1);
    expect(timeFactor(40, 20)).toBe(0.5);
    expect(timeFactor(30, 20)).toBeCloseTo(2 / 3, 9);
    expect(timeFactor(1000, 20)).toBe(0.5);
  });
  it('does not scale a run with no time or no par', () => {
    expect(timeFactor(0, 20)).toBe(1);
    expect(timeFactor(20, 0)).toBe(1);
    expect(timeFactor(Number.NaN, 20)).toBe(1);
  });
});

describe('score', () => {
  it('is the weighted shares, scaled by the time factor', () => {
    const t: Tally = { nodesEaten: 5, nodesSeen: 10, wordsEaten: 50, wordsSeen: 100, jumps: 2, holes: 4 };
    expect(score(t, 10, 20)).toBeCloseTo(0.4 * 0.5 + 0.4 * 0.5 + 0.2 * 0.5, 9);
    expect(score(t, 40, 20)).toBeCloseTo(0.5 * 0.5, 9);
  });
  it('is one for everything eaten and every hole jumped, at par', () => {
    const t: Tally = { nodesEaten: 10, nodesSeen: 10, wordsEaten: 100, wordsSeen: 100, jumps: 4, holes: 4 };
    expect(score(t, 20, 20)).toBeCloseTo(1, 9);
  });
  it('is zero for nothing eaten, and never above one for more eaten than seen', () => {
    expect(score(full, 20, 20)).toBe(0);
    expect(score({ ...full, nodesEaten: 99, wordsEaten: 999, jumps: 99 }, 20, 20)).toBeLessThanOrEqual(1);
  });
  it('without holes weighs nodes and words 0.5 each', () => {
    const t: Tally = { nodesEaten: 10, nodesSeen: 10, wordsEaten: 0, wordsSeen: 100, jumps: 0, holes: 0 };
    expect(score(t, 20, 20)).toBeCloseTo(0.5, 9);
  });
});

describe('the twelve grades', () => {
  it('are in order, A++ to D-', () => {
    expect(GRADES).toEqual(['A++', 'A+', 'A', 'A−', 'B+', 'B', 'B−', 'C+', 'C', 'C−', 'D', 'D−']);
    expect(GRADES).toHaveLength(12);
    expect(THRESHOLDS).toHaveLength(11);
  });
  it('start at 0.56 and fall 0.048 a step', () => {
    expect(THRESHOLDS[0]).toBe(0.56);
    for (let i = 1; i < THRESHOLDS.length; i += 1) {
      expect((THRESHOLDS[i - 1] ?? 0) - (THRESHOLDS[i] ?? 0)).toBeCloseTo(0.048, 9);
    }
    expect(THRESHOLDS.at(-1)).toBe(0.08);
  });
  it.each(THRESHOLDS.map((t, i) => [i, t] as const))('grade %i: %f earns it, a hair under earns the next', (i, t) => {
    expect(gradeFor(t)).toBe(GRADES[i]);
    expect(gradeFor(t - 1e-6)).toBe(GRADES[i + 1]);
    expect(gradeFor(t + 0.01)).toBe(GRADES[i]);
  });
  it('gives D- below 0.08, and A++ to any score above 0.56', () => {
    expect(gradeFor(0)).toBe('D−');
    expect(gradeFor(0.0799)).toBe('D−');
    expect(gradeFor(1)).toBe('A++');
    expect(gradeFor(Number.NaN)).toBe('D−');
  });
  it('does not lose a grade to float rounding at a threshold', () => {
    expect(gradeFor(0.4 * 0.5 + 0.4 * 0.5 + 0.2 * 0.8)).toBe('A++');
    expect(gradeFor(0.28 + 0.28)).toBe('A++');
  });
});

describe('breakdown', () => {
  it('reports the counts that made the score', () => {
    expect(breakdown({ nodesEaten: 7, nodesSeen: 9, wordsEaten: 123, wordsSeen: 400, jumps: 2, holes: 3 })).toEqual({
      nodes: 7,
      words: 123,
      jumps: 2,
    });
  });
});

describe('best time', () => {
  it('records the first finish for a surface kind and then only a faster one', () => {
    let times = {};
    const first = withBest(times, 'feed', 61_234.4);
    expect(first).toMatchObject({ isBest: true, best: 61_234 });
    times = first.times;
    const slower = withBest(times, 'feed', 70_000);
    expect(slower).toMatchObject({ isBest: false, best: 61_234 });
    expect(slower.times).toBe(times);
    expect(withBest(times, 'feed', 59_000)).toMatchObject({ isBest: true, best: 59_000 });
  });
  it('keeps one time per kind', () => {
    const a = withBest({}, 'feed', 60_000).times;
    const b = withBest(a, 'profile', 90_000).times;
    expect(b).toEqual({ feed: 60_000, profile: 90_000 });
  });
  it('reads only positive numbers under known kinds', () => {
    expect(parseBest({ feed: 5000.4, profile: -1, nonsense: 3, reading: 'x' })).toEqual({ feed: 5000 });
    expect(parseBest([])).toBeUndefined();
    expect(parseBest(null)).toBeUndefined();
    expect(parseBest('x')).toBeUndefined();
  });

  describe('on the device', () => {
    const store = new Map<string, string>();
    const original = Object.getOwnPropertyDescriptor(globalThis, 'localStorage');
    beforeEach(() => {
      store.clear();
      Object.defineProperty(globalThis, 'localStorage', {
        configurable: true,
        value: {
          getItem: (k: string) => store.get(k) ?? null,
          setItem: (k: string, v: string) => void store.set(k, v),
          removeItem: (k: string) => void store.delete(k),
        },
      });
    });
    afterEach(() => {
      if (original) Object.defineProperty(globalThis, 'localStorage', original);
      else Reflect.deleteProperty(globalThis, 'localStorage');
    });
    it('round-trips through the stored value and survives a corrupt one', () => {
      expect(loadBest()).toEqual({});
      expect(saveBest({ feed: 61_000 })).toBe(true);
      expect(store.get(BEST_KEY)).toBe('{"feed":61000}');
      expect(loadBest()).toEqual({ feed: 61_000 });
      store.set(BEST_KEY, '{not json');
      expect(loadBest()).toEqual({});
    });
  });
});
