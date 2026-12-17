import { describe, expect, it } from 'vitest';
import {
  BOTTLE_REGIONS,
  BOTTLE_TOTAL,
  FIELD_H,
  FIELD_W,
  HALL_TEMP_C,
  STORE_DEPTH_M,
  STORE_TEMP_C,
  WATER_DEPTH_M,
  bottleSpecks,
  rackDepth,
  readingAt,
  speckPath,
  stratumAt,
  tempAtDepth,
} from '../cellar-strata';

describe('the cellar descent', () => {
  it('reads the same temperatures the page prints', () => {
    expect(tempAtDepth(0)).toBe(HALL_TEMP_C);
    expect(tempAtDepth(0.4)).toBe(18);
    expect(tempAtDepth(STORE_DEPTH_M)).toBe(STORE_TEMP_C);
    expect(tempAtDepth(WATER_DEPTH_M)).toBe(13);
    expect(readingAt(0.5)).toEqual({ depth: 1.6, temp: 15 });
  });

  it('hangs nine racks from 0.4 m to 2.0 m, above the water', () => {
    expect(Array.from({ length: 9 }, (_, i) => rackDepth(i))).toEqual([0.4, 0.6, 0.8, 1, 1.2, 1.4, 1.6, 1.8, 2]);
    expect(rackDepth(8)).toBeLessThan(WATER_DEPTH_M);
  });

  it('names the ground at every depth', () => {
    expect(stratumAt(0.1)).toBe('fill');
    expect(stratumAt(0.6)).toBe('crust');
    expect(stratumAt(1.8)).toBe('clay');
    expect(stratumAt(2.8)).toBe('water');
    expect(stratumAt(3.2)).toBe('store');
    expect(stratumAt(80)).toBe('rock');
  });
});

describe('the bottle field', () => {
  const specks = bottleSpecks();

  it('counts 1,400 bottles by region', () => {
    expect(BOTTLE_REGIONS.reduce((s, r) => s + r.n, 0)).toBe(BOTTLE_TOTAL);
    expect(specks).toHaveLength(BOTTLE_TOTAL);
    for (const r of BOTTLE_REGIONS) expect(specks.filter((s) => s.region === r.id)).toHaveLength(r.n);
  });

  it('draws every speck as its own irregular outline inside the field, off any grid', () => {
    const shapes = new Set(specks.map((s) => JSON.stringify(s.steps)));
    expect(shapes.size).toBe(BOTTLE_TOTAL);
    for (const s of specks) {
      expect(s.steps.length).toBeGreaterThanOrEqual(4);
      expect(s.x).toBeGreaterThan(-20);
      expect(s.x).toBeLessThan(FIELD_W + 20);
      expect(s.y).toBeGreaterThan(-20);
      expect(s.y).toBeLessThan(FIELD_H + 20);
    }
    // no shared row: far fewer specks share a start height than a 35-wide grid would
    const ys = new Map<number, number>();
    for (const s of specks) ys.set(s.y, (ys.get(s.y) ?? 0) + 1);
    expect(Math.max(...ys.values())).toBeLessThan(20);
  });

  it('is deterministic and writes straight steps only', () => {
    expect(bottleSpecks()).toEqual(specks);
    const d = speckPath(specks, 'mosel', 0) + speckPath(specks, 'mosel', 1);
    expect(d).not.toMatch(/[ACQSTacqst]/);
    expect((d.match(/M/g) ?? []).length).toBe(260);
  });
});
