import { describe, expect, it } from 'vitest';
import { chronicle } from '../history';
import { DIVISION_ORDER, MAX_THICK, MIN_THICK, PITH, arcPath, buildRings, crackAngle, outerRadius, outlinePath } from '../rings';

describe('the rings of the academy', () => {
  const rows = chronicle();
  const rings = buildRings(rows);

  it('has one ring per year, first year at the pith, each ring starting where the last ends', () => {
    expect(rings).toHaveLength(rows.length);
    expect(rings[0]!.inner).toBe(PITH);
    expect(rings.map((r) => r.year)).toEqual(rows.map((r) => r.year));
    rings.slice(1).forEach((r, i) => expect(r.inner).toBeCloseTo(rings[i]!.outer, 6));
  });

  it('is as thick as the year is busy, within the limits', () => {
    for (const r of rings) {
      const thick = r.outer - r.inner;
      expect(thick).toBeGreaterThanOrEqual(MIN_THICK - 1e-9);
      expect(thick).toBeLessThanOrEqual(MAX_THICK + 1e-9);
    }
    const busiest = rings.reduce((a, r) => (r.papers > a.papers ? r : a));
    expect(busiest.outer - busiest.inner).toBeCloseTo(MAX_THICK, 6);
  });

  it('splits each year into arcs that close the circle, one per division that published', () => {
    for (const r of rings) {
      const span = r.arcs.reduce((a, x) => a + (x.to - x.from), 0);
      expect(span).toBeCloseTo(Math.PI * 2, 6);
      expect(r.arcs.reduce((a, x) => a + x.count, 0)).toBe(r.papers);
      for (const a of r.arcs) if (a.division) expect(DIVISION_ORDER).toContain(a.division);
    }
  });

  it('draws the same shape every time (seeded by the year) and never lets neighbours cross', () => {
    expect(outlinePath(rings[3]!)).toBe(outlinePath(buildRings(rows)[3]!));
    for (let i = 1; i < rings.length; i++) {
      for (let deg = 0; deg < 360; deg += 6) {
        const t = (deg * Math.PI) / 180;
        expect(outerRadius(rings[i]!, t)).toBeGreaterThan(outerRadius(rings[i - 1]!, t));
      }
    }
  });

  it('writes an arc path for every arc', () => {
    rings.forEach((r, i) => r.arcs.forEach((a) => expect(arcPath(rings, i, a)).toMatch(/^M[-\d. L]+Z$/)));
  });

  it('spreads the twelve cracks apart', () => {
    const angles = Array.from({ length: 12 }, (_, i) => crackAngle(i));
    expect(new Set(angles.map((a) => a.toFixed(3))).size).toBe(12);
  });
});
