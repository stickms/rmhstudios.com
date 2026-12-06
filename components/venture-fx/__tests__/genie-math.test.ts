import { describe, expect, it } from 'vitest';
import { genieSlices, pinchAt, sliceTransform, slideAt } from '../genie-math';
import type { GenieOptions } from '../genie-math';

const box: GenieOptions = { height: 400, width: 600, from: 'bottom' };

/** Where slice edges land on screen: top of slice i is originY + ty; bottom is that plus its scaled height. */
function edges(q: number, o: GenieOptions, n = 12) {
  const s = genieSlices(n, q, o);
  return s.map((x) => {
    const h = (x.bottom - x.top) * o.height;
    const top = x.originY + x.ty;
    return { top, bottom: top + h * x.sy, sx: x.sx, tx: x.tx, alpha: x.alpha };
  });
}

describe('genie slices', () => {
  it('is the identity when flat', () => {
    for (const s of genieSlices(10, 0, box)) {
      expect(s.tx).toBe(0);
      expect(s.ty).toBe(0);
      expect(s.sx).toBe(1);
      expect(s.sy).toBeCloseTo(1, 10);
      expect(s.alpha).toBe(1);
    }
  });

  it('tiles without gaps or overlaps at every amount', () => {
    for (const q of [0, 0.1, 0.33, 0.5, 0.77, 0.95, 1]) {
      for (const from of ['bottom', 'top'] as const) {
        const e = edges(q, { ...box, from });
        for (let i = 1; i < e.length; i++) expect(e[i]!.top).toBeCloseTo(e[i - 1]!.bottom, 6);
      }
    }
  });

  it('collapses entirely into the bottle beyond the bottom edge', () => {
    const e = edges(1, box);
    const target = 400 * 1.6;
    for (const x of e) {
      expect(x.top).toBeCloseTo(target, 6);
      expect(x.bottom).toBeCloseTo(target, 6);
      expect(x.sx).toBeCloseTo(0.08, 6);
      expect(x.alpha).toBe(0);
    }
  });

  it('collapses beyond the top edge when leaving at the top', () => {
    const e = edges(1, { ...box, from: 'top' });
    for (const x of e) {
      expect(x.top).toBeCloseTo(-400 * 0.6, 6);
      expect(x.bottom).toBeCloseTo(-400 * 0.6, 6);
    }
  });

  it('pinches the end nearest the bottle first, so the outline curves', () => {
    const e = edges(0.45, box);
    expect(e[e.length - 1]!.sx).toBeLessThan(e[0]!.sx);
    for (let i = 1; i < e.length; i++) expect(e[i]!.sx).toBeLessThanOrEqual(e[i - 1]!.sx + 1e-12);
    const top = edges(0.45, { ...box, from: 'top' });
    expect(top[0]!.sx).toBeLessThan(top[top.length - 1]!.sx);
  });

  it('is monotonic in the amount for every slice', () => {
    let prev = genieSlices(8, 0, box).map((s) => ({ ...s }));
    for (let q = 0.05; q <= 1.0001; q += 0.05) {
      const next = genieSlices(8, q, box).map((s) => ({ ...s }));
      for (let i = 0; i < 8; i++) {
        expect(next[i]!.sx).toBeLessThanOrEqual(prev[i]!.sx + 1e-12);
        expect(next[i]!.ty).toBeGreaterThanOrEqual(prev[i]!.ty - 1e-9);
      }
      prev = next;
    }
  });

  it('slides the neck toward the origin', () => {
    const left = genieSlices(6, 1, { ...box, originX: 0.1 });
    for (const s of left) expect(s.tx).toBeCloseTo((0.1 - 0.5) * 600, 6);
    const mid = genieSlices(6, 1, box);
    for (const s of mid) expect(s.tx).toBeCloseTo(0, 6);
  });

  it('reuses the output array and tolerates nonsense input', () => {
    const out = genieSlices(4, 0.5, box);
    expect(genieSlices(4, 0.6, box, out)).toBe(out);
    expect(genieSlices(0, Number.NaN, { ...box, height: 0, width: -1 })).toHaveLength(1);
  });

  it('has slide and pinch curves pinned at both ends', () => {
    expect(slideAt(0, 0)).toBe(0);
    expect(slideAt(1, 0)).toBe(0);
    expect(slideAt(0, 1)).toBe(1);
    expect(pinchAt(0, 1)).toBe(1);
    expect(pinchAt(1, 0.5)).toBeGreaterThan(pinchAt(0, 0.5));
  });

  it('writes a CSS transform', () => {
    const [s] = genieSlices(1, 0, box);
    expect(sliceTransform(s!)).toBe('translate(0.00px, 0.00px) scale(1.0000, 1.0000)');
  });
});
