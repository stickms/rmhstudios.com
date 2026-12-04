/**
 * `VirtualPostList`'s flyover widening (Sprint 16, 21): the pure range extractor and the predicate that decides when the
 * list tells the engine its mounted rows changed (V-8). No DOM, no React.
 */
import { describe, expect, it } from 'vitest';
import { defaultRangeExtractor } from '@tanstack/react-virtual';
import { flyoverRange, rowsChanged, type RowExtent } from '../virtual-range';

const ROW = 300;
/** Fifty rows of 300 px starting 400 px down the page (a header above the list, like a profile's). */
const LIST_TOP = 400;
const extent = (i: number): RowExtent | undefined =>
  i >= 0 && i < 50 ? { start: LIST_TOP + i * ROW, end: LIST_TOP + (i + 1) * ROW } : undefined;

/** What the virtualizer hands the extractor for a viewport at `scrollY`, 800 px high (its own overscan is in rows). */
function rangeAt(scrollY: number, overscan = 1) {
  const startIndex = Math.max(0, Math.floor((scrollY - LIST_TOP) / ROW));
  const endIndex = Math.min(49, Math.floor((scrollY + 800 - LIST_TOP) / ROW));
  return { startIndex, endIndex, overscan, count: 50 };
}

describe('flyoverRange', () => {
  it('with no extra it is exactly the library range', () => {
    for (const y of [0, 1200, 5000, 14000]) {
      const range = rangeAt(y);
      expect(flyoverRange(range, 0, y, extent)).toEqual(defaultRangeExtractor(range));
    }
  });

  it('is the library range for a negative or NaN extra, too', () => {
    const range = rangeAt(5000);
    expect(flyoverRange(range, -10, 5000, extent)).toEqual(defaultRangeExtractor(range));
    expect(flyoverRange(range, Number.NaN, 5000, extent)).toEqual(defaultRangeExtractor(range));
  });

  it('with an extra it adds the rows above whose extent reaches into the band', () => {
    const y = 9000;
    const range = rangeAt(y);
    const base = defaultRangeExtractor(range);
    const wide = flyoverRange(range, 2 * 800, y, extent);
    // The band reaches up to y - 1600 = 7400: the first row ending below that is index 23 (ends 400 + 24 * 300 = 7600).
    expect(wide[0]).toBe(23);
    expect(wide.slice(wide.length - base.length)).toEqual(base);
    expect(wide).toEqual([...Array(wide.length).keys()].map((n) => (wide[0] as number) + n));
    expect(wide.length).toBeGreaterThan(base.length);
  });

  it('adds nothing when the default range already reaches the band', () => {
    const y = 1000;
    const range = rangeAt(y);
    expect(flyoverRange(range, 300, y, extent)).toEqual(defaultRangeExtractor(range));
  });

  it('stops at the top of the list and at an index with no extent', () => {
    const y = 1000;
    const range = rangeAt(y);
    const wide = flyoverRange(range, 10 * 800, y, extent);
    expect(wide[0]).toBe(0);
    const holes = (i: number) => (i < 10 ? undefined : extent(i));
    expect(flyoverRange(rangeAt(9000), 10 * 800, 9000, holes)[0]).toBe(10);
  });

  it('adds at most about WINDOW_ABOVE viewport heights of rows (memory)', () => {
    const y = 9000;
    const range = rangeAt(y);
    const extra = flyoverRange(range, 800 * 1.5, y, extent).length - defaultRangeExtractor(range).length;
    // 1.5 viewport heights of 300 px rows, give or take the row straddling the limit.
    expect(extra).toBeGreaterThanOrEqual(3);
    expect(extra).toBeLessThanOrEqual(6);
  });

  it('is empty for an empty list', () => {
    expect(flyoverRange({ startIndex: 0, endIndex: 0, overscan: 1, count: 0 }, 1000, 0, () => undefined)).toEqual([]);
  });
});

describe('rowsChanged (when the list raises invalidate)', () => {
  it('fires before the first report and on a new key set', () => {
    expect(rowsChanged(null, ['a', 'b'])).toBe(true);
    expect(rowsChanged(['a', 'b'], ['a', 'b', 'c'])).toBe(true);
    expect(rowsChanged(['a', 'b'], ['b', 'c'])).toBe(true);
    expect(rowsChanged(['a', 'b'], ['b', 'a'])).toBe(true);
    expect(rowsChanged(['a'], [])).toBe(true);
  });

  it('does not fire on an equal key set', () => {
    expect(rowsChanged(['a', 'b'], ['a', 'b'])).toBe(false);
    expect(rowsChanged([], [])).toBe(false);
    expect(rowsChanged([1, 2], [1, 2])).toBe(false);
  });
});
