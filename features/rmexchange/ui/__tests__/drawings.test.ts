import { afterEach, describe, expect, it, vi } from 'vitest';
import type { Candle } from '@features/rmexchange/engine/types';
import {
  fibPrice,
  hitTest,
  logicalToTime,
  parse,
  serialize,
  snap,
  timeToLogical,
  type Drawing,
  type Projected,
} from '../chart/drawings';
import { DEFAULT_INDICATORS, loadDrawings, loadIndicators, saveDrawings, saveIndicators } from '../chart/storage';

const MIN = 60_000;
const T0 = Date.UTC(2026, 11, 4, 15, 0);
const times = (n: number, step: number, from = T0) => Array.from({ length: n }, (_, i) => from + i * step);

const sample: Drawing[] = [
  { id: 'a', kind: 'trend', points: [{ t: T0, p: 100 }, { t: T0 + 5 * MIN, p: 110 }] },
  { id: 'b', kind: 'hline', points: [{ t: T0, p: 105.5 }] },
  { id: 'c', kind: 'text', points: [{ t: T0 + MIN, p: 101 }], text: 'breakout?' },
  { id: 'd', kind: 'fib', points: [{ t: T0, p: 100 }, { t: T0 + 9 * MIN, p: 120 }] },
];

describe('serialization', () => {
  it('round-trips every kind', () => {
    expect(parse(serialize(sample))).toEqual(sample);
  });

  it('drops malformed entries and unknown formats instead of throwing', () => {
    const raw = JSON.stringify({
      v: 1,
      drawings: [
        sample[0],
        { id: 'x', kind: 'laser', points: [{ t: 1, p: 1 }] },
        { id: 'y', kind: 'trend', points: [{ t: 1, p: 1 }] }, // one point short
        { id: 'z', kind: 'hline', points: [{ t: 'soon', p: 1 }] },
        null,
      ],
    });
    expect(parse(raw)).toEqual([sample[0]]);
    expect(parse('{not json')).toEqual([]);
    expect(parse(JSON.stringify({ v: 99, drawings: sample }))).toEqual([]);
    expect(parse(null)).toEqual([]);
  });
});

describe('storage', () => {
  afterEach(() => vi.unstubAllGlobals());
  const memory = () => {
    const m = new Map<string, string>();
    vi.stubGlobal('localStorage', {
      getItem: (k: string) => m.get(k) ?? null,
      setItem: (k: string, v: string) => void m.set(k, v),
      removeItem: (k: string) => void m.delete(k),
    });
    return m;
  };

  it('keeps drawings per symbol and removes the key when none are left', () => {
    const m = memory();
    saveDrawings('PEAR', sample);
    expect(loadDrawings('PEAR')).toEqual(sample);
    expect(loadDrawings('MHRD')).toEqual([]);
    saveDrawings('PEAR', []);
    expect(m.has('rmexchange.drawings.PEAR')).toBe(false);
  });

  it('merges saved indicator settings over the defaults and clamps periods', () => {
    const m = memory();
    expect(loadIndicators()).toEqual(DEFAULT_INDICATORS);
    saveIndicators({ ...DEFAULT_INDICATORS, rsi: { on: true }, ma: { on: true, period: 50 } });
    expect(loadIndicators().rsi.on).toBe(true);
    expect(loadIndicators().ma).toEqual({ on: true, period: 50 });
    m.set('rmexchange.indicators', JSON.stringify({ ema: { on: true, period: 9999 }, bogus: 1 }));
    expect(loadIndicators().ema).toEqual({ on: true, period: 200 });
    m.set('rmexchange.indicators', 'garbage');
    expect(loadIndicators()).toEqual(DEFAULT_INDICATORS);
  });
});

describe('time <-> logical mapping', () => {
  it('interpolates inside the bars and extends by the bar length outside them', () => {
    const t = times(10, MIN);
    expect(timeToLogical(t, T0 + 3 * MIN + 30_000, MIN)).toBe(3.5);
    expect(timeToLogical(t, T0 - 2 * MIN, MIN)).toBe(-2);
    expect(timeToLogical(t, T0 + 12 * MIN, MIN)).toBe(12);
    for (const l of [-3, 0, 2.25, 9, 15.5]) expect(logicalToTime(t, timeToLogical(t, logicalToTime(t, l, MIN), MIN), MIN)).toBeCloseTo(logicalToTime(t, l, MIN), 6);
  });

  it('keeps an anchor at the same time across an interval change', () => {
    const anchor = T0 + 37 * MIN + 30_000; // 15:37:30
    const oneMin = times(120, MIN);
    const fiveMin = times(24, 5 * MIN);
    const l1 = timeToLogical(oneMin, anchor, MIN);
    const l5 = timeToLogical(fiveMin, anchor, 5 * MIN);
    expect(l1).toBe(37.5); // inside the 15:37 bar
    expect(l5).toBe(7.5); // inside the 15:35 bar, half way: same instant
    expect(logicalToTime(oneMin, l1, MIN)).toBe(anchor);
    expect(logicalToTime(fiveMin, l5, 5 * MIN)).toBe(anchor);
    // And when the newer interval has a gap (a market closed between bars) the anchor still lands between them.
    const gapped = [T0, T0 + 5 * MIN, T0 + 60 * MIN];
    expect(logicalToTime(gapped, timeToLogical(gapped, anchor, 5 * MIN), 5 * MIN)).toBe(anchor);
  });

  it('returns NaN with no bars, so nothing is drawn', () => {
    expect(timeToLogical([], T0, MIN)).toBeNaN();
  });
});

describe('magnet and fib', () => {
  const c = (t: number, o: number, h: number, l: number, cl: number): Candle => ({ t, o: String(o), h: String(h), l: String(l), c: String(cl), v: '1' });
  it('snaps to the nearest bar and its nearest OHLC price', () => {
    const bars = [c(T0, 10, 12, 9, 11), c(T0 + MIN, 11, 15, 10, 14)];
    expect(snap(bars, 0.7, 14.6)).toEqual({ t: T0 + MIN, p: 15 });
    expect(snap(bars, -4, 9.2)).toEqual({ t: T0, p: 9 });
    expect(snap([], 0, 1)).toBeNull();
  });

  it('puts level 0 at the second anchor and 1 at the first', () => {
    expect(fibPrice(sample[3], 0)).toBe(120);
    expect(fibPrice(sample[3], 1)).toBe(100);
    expect(fibPrice(sample[3], 0.5)).toBe(110);
  });
});

describe('hit testing', () => {
  const items: Projected[] = [
    { drawing: sample[0], pts: [{ x: 0, y: 100 }, { x: 100, y: 0 }] },
    { drawing: sample[1], pts: [{ x: 50, y: 200 }] },
  ];
  it('finds a line within tolerance and prefers the selected drawing’s handles', () => {
    expect(hitTest(items, { x: 50, y: 52 }, 6, null)).toEqual({ id: 'a', handle: null });
    expect(hitTest(items, { x: 300, y: 203 }, 6, null)).toEqual({ id: 'b', handle: null });
    expect(hitTest(items, { x: 300, y: 120 }, 6, null)).toBeNull();
    expect(hitTest(items, { x: 98, y: 4 }, 6, 'a')).toEqual({ id: 'a', handle: 1 });
  });
});
