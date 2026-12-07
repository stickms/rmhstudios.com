import { describe, expect, it } from 'vitest';
import { barInside, buildRuler, compactPrice, median } from '@/lib/homes/plat';
import { LOT_CODES, LOT_LEGEND } from '@/lib/homes/lot';

describe('the plat sheet arithmetic', () => {
  it('takes the median of an odd and an even list, and 0 of none', () => {
    expect(median([3, 1, 2])).toBe(2);
    expect(median([4, 1, 2, 3])).toBe(2.5);
    expect(median([])).toBe(0);
  });

  it('writes a price in a few characters', () => {
    expect(compactPrice(950)).toBe('$950');
    expect(compactPrice(1900)).toBe('$1.9k');
    expect(compactPrice(389_000)).toBe('$389k');
    expect(compactPrice(1_250_000)).toBe('$1.3M');
    expect(compactPrice(0)).toBe('—');
  });

  it('spreads prices over bars that count every price once, from a round floor to a round ceiling', () => {
    const prices = [950, 1200, 1200, 2800, 3100, 4200];
    const r = buildRuler(prices, 12);
    expect(r.bars.reduce((a, b) => a + b, 0)).toBe(prices.length);
    expect(r.min).toBeLessThanOrEqual(950);
    expect(r.max).toBeGreaterThanOrEqual(4200);
    expect(buildRuler([], 6).bars).toEqual([0, 0, 0, 0, 0, 0]);
  });

  it('marks a bar inside a range by its centre', () => {
    const r = buildRuler([1000, 2000, 3000], 3);
    expect(barInside(r, 0, undefined, undefined)).toBe(true);
    expect(barInside(r, 0, r.max, undefined)).toBe(false);
  });
});

describe('the Sanborn lot code', () => {
  it('gives every legend entry a fill and a letter, so colour is never the only sign', () => {
    for (const row of LOT_LEGEND) {
      for (const type of row.types) {
        expect(LOT_CODES[type].fill).toBe(row.fill);
        expect(LOT_CODES[type].letter).toMatch(/^[A-Z]$/);
      }
    }
  });
});
