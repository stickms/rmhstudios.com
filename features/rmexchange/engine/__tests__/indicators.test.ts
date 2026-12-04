import { describe, expect, it } from 'vitest';
import { bollinger, ema, macd, rsi, sma, vwap } from '../indicators';
import type { Candle } from '../types';

const bars = (closes: number[], vol = 1): Candle[] =>
  closes.map((c, i) => ({ t: i * 60_000, o: String(c), h: String(c), l: String(c), c: String(c), v: String(vol) }));

// Wilder's worked example as published by StockCharts ("RSI" ChartSchool article), 14 periods.
const WILDER = [
  44.34, 44.09, 44.15, 43.61, 44.33, 44.83, 45.1, 45.42, 45.84, 46.08, 45.89, 46.03, 45.61, 46.28, 46.28, 46.0, 46.03,
  46.41, 46.22, 45.64,
];

describe('indicators', () => {
  it('SMA and EMA', () => {
    expect(sma(bars([1, 2, 3, 4, 5]), 3).map((p) => p.value)).toEqual([2, 3, 4]);
    // k = 0.5: 1, 1.5, 2.25, 3.125 -> from the 2nd bar on.
    expect(ema(bars([1, 2, 3, 4]), 3).map((p) => p.value)).toEqual([2.25, 3.125]);
  });

  it('VWAP weights the typical price by volume', () => {
    const c: Candle[] = [
      { t: 0, o: '10', h: '12', l: '8', c: '10', v: '1' },
      { t: 1, o: '20', h: '22', l: '18', c: '20', v: '3' },
    ];
    expect(vwap(c).map((p) => p.value)).toEqual([10, 17.5]);
  });

  it('Bollinger Bands of 1..20: mean 10.5 ± 2 population SD (√33.25)', () => {
    const b = bollinger(bars(Array.from({ length: 20 }, (_, i) => i + 1)), 20, 2);
    expect(b).toHaveLength(1);
    expect(b[0].middle).toBe(10.5);
    expect(b[0].upper).toBeCloseTo(10.5 + 2 * Math.sqrt(33.25), 10);
    expect(b[0].lower).toBeCloseTo(10.5 - 2 * Math.sqrt(33.25), 10);
  });

  it("RSI matches Wilder's published example", () => {
    const r = rsi(bars(WILDER), 14).map((p) => p.value);
    // Published: 70.53, 66.32, 66.55, 69.41, 66.36, 57.97, computed from averages rounded to 2 places (0.24 / 0.10
    // for the first). Unrounded Wilder smoothing lands within 0.1 of each.
    const published = [70.53, 66.32, 66.55, 69.41, 66.36, 57.97];
    published.forEach((v, i) => expect(Math.abs(r[i] - v)).toBeLessThan(0.1));
    // By hand: 14 changes gain 3.34 and lose 1.40 in total.
    expect(r[0]).toBeCloseTo(100 - 100 / (1 + 3.34 / 1.4), 10);
    expect(rsi(bars([1, 2, 3, 4]), 3).map((p) => p.value)).toEqual([100]);
  });

  it('MACD is the fast-slow EMA gap, its signal EMA and the histogram', () => {
    // fast 2 (k 2/3), slow 3 (k 1/2), signal 2 on closes 1, 2, 4, 8.
    // fast: 1, 5/3, 29/9, 173/27; slow: 1, 1.5, 2.75, 5.375 -> macd from bar 3: 29/9-2.75, 173/27-5.375.
    const m = macd(bars([1, 2, 4, 8]), 2, 3, 2);
    const m0 = 29 / 9 - 2.75;
    const m1 = 173 / 27 - 5.375;
    const s1 = m1 * (2 / 3) + m0 / 3;
    expect(m.map((p) => p.t)).toEqual([120_000, 180_000]);
    expect(m[0].macd).toBeCloseTo(m0, 12);
    expect(m[0].signal).toBeCloseTo(m0, 12);
    expect(m[1].macd).toBeCloseTo(m1, 12);
    expect(m[1].signal).toBeCloseTo(s1, 12);
    expect(m[1].hist).toBeCloseTo(m1 - s1, 12);
  });
});
