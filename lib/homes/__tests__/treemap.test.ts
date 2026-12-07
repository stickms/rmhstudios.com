import { describe, expect, it } from 'vitest';
import { squarify } from '@/lib/homes/treemap';

describe('the rent-split floor plan', () => {
  it('tiles the box: the areas add up to 1 and each is its share', () => {
    const values = [1200, 800, 600, 400];
    const rects = squarify(values, 1.6, 1);
    const total = values.reduce((a, b) => a + b, 0);
    let sum = 0;
    rects.forEach((r, i) => {
      const area = r.w * r.h;
      sum += area;
      expect(area).toBeCloseTo((values[i] as number) / total, 6);
      expect(r.x).toBeGreaterThanOrEqual(-1e-9);
      expect(r.x + r.w).toBeLessThanOrEqual(1 + 1e-9);
      expect(r.y + r.h).toBeLessThanOrEqual(1 + 1e-9);
    });
    expect(sum).toBeCloseTo(1, 6);
  });

  it('keeps the order of the input, gives a zero room no area and survives an empty list', () => {
    const rects = squarify([0, 5, 5]);
    expect(rects.map((r) => r.index)).toEqual([0, 1, 2]);
    expect(rects[0]?.w).toBe(0);
    expect(squarify([])).toEqual([]);
    expect(squarify([0, 0])[1]?.w).toBe(0);
  });

  it('a single room fills the box', () => {
    expect(squarify([7])[0]).toMatchObject({ x: 0, y: 0, w: 1, h: 1 });
  });
});
