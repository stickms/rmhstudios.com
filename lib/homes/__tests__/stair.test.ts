import { describe, expect, it } from 'vitest';
import { buildStair, stairPath } from '@/lib/homes/stair';

const D = (n: number) => new Date(Date.UTC(2026, 10, n)).toISOString();

describe('the stair profile', () => {
  it('has no stair when the price never changed', () => {
    expect(buildStair([], 0, 1)).toBeNull();
  });

  it('starts at the price before the first change and steps in time order', () => {
    const s = buildStair(
      [
        { changedAt: D(20), oldPrice: 2950, newPrice: 2800 },
        { changedAt: D(10), oldPrice: 3000, newPrice: 2950 },
      ],
      Date.UTC(2026, 10, 1),
      Date.UTC(2026, 10, 25),
    );
    expect(s?.steps.map((x) => x.price)).toEqual([3000, 2950, 2800]);
    expect(s?.min).toBe(2800);
    expect(s?.max).toBe(3000);
  });

  it('draws a path inside its box, high prices at the top', () => {
    const s = buildStair([{ changedAt: D(10), oldPrice: 3000, newPrice: 2800 }], Date.UTC(2026, 10, 1), Date.UTC(2026, 10, 20));
    expect(s).not.toBeNull();
    const d = stairPath(s!, 100, 40);
    expect(d.startsWith('M6.0 6.0')).toBe(true);
    expect(d).toContain('V34.0');
  });
});
