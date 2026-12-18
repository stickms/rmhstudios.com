import { describe, expect, it } from 'vitest';
import { tickSet } from '../paper/lists';

describe('the tick labels under a column chart', () => {
  it('names every column when they all fit, and the newest first of all when they do not', () => {
    expect([...tickSet(6, 300)].sort((a, b) => a - b)).toEqual([0, 1, 2, 3, 4, 5]);
    const few = tickSet(20, 300);
    expect(few.has(19)).toBe(true);
    // 20 labels of 40px do not fit in 300px: every third is named, counted back from the newest
    expect([...few].every((i) => (19 - i) % 3 === 0)).toBe(true);
    expect(few.size).toBeLessThanOrEqual(Math.floor(300 / 40) + 1);
  });

  it('never leaves two named columns closer than the label needs', () => {
    for (const [count, width] of [[14, 300], [30, 310], [9, 280], [60, 1100]] as const) {
      const at = [...tickSet(count, width)].sort((a, b) => a - b);
      const gap = (width / count) * Math.min(...at.slice(1).map((n, i) => n - at[i]!));
      if (at.length > 1) expect(gap).toBeGreaterThanOrEqual(width / count);
      expect(at.length * 40).toBeLessThanOrEqual(width + 40);
    }
  });

  it('falls back to the first, the last and a few between before the width is known', () => {
    const t = tickSet(14, 0);
    expect(t.has(0) && t.has(13)).toBe(true);
    expect(t.size).toBeLessThan(14);
  });
});
