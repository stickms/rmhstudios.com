// @vitest-environment node
import { describe, expect, it } from 'vitest';
import { morphAt, particleCount, particleGrid, PARTICLES_DESKTOP, PARTICLES_PHONE } from '../motion/webgl/particles-math';
import type { Morph } from '../motion/webgl/particles-math';

describe('particleCount / particleGrid', () => {
  it('uses about 40k on desktop and 12k on phones', () => {
    expect(particleCount(false)).toBe(PARTICLES_DESKTOP);
    expect(particleCount(true)).toBe(PARTICLES_PHONE);
  });
  it('lays the count out as a 16:9 grid within 2% of the target', () => {
    for (const n of [PARTICLES_DESKTOP, PARTICLES_PHONE]) {
      const { cols, rows } = particleGrid(n);
      expect(cols / rows).toBeCloseTo(16 / 9, 1);
      expect(Math.abs(cols * rows - n) / n).toBeLessThan(0.02);
    }
  });
  it('never returns an empty grid', () => {
    expect(particleGrid(0)).toEqual({ cols: 2, rows: 1 });
  });
});

describe('morphAt', () => {
  const centers = [500, 1500, 2600];
  const at = (y: number): Morph => morphAt(centers, y, { from: 0, to: 0, mix: 0 });

  it('holds picture A while chapter one is at the centre, and before it', () => {
    expect(at(500)).toEqual({ from: 0, to: 1, mix: 0 });
    expect(at(-400)).toEqual({ from: 0, to: 1, mix: 0 });
    expect(at(500 + 0.25 * 1000).mix).toBe(0);
  });
  it('is half-way midway between two chapters', () => {
    expect(at(1000).mix).toBeCloseTo(0.5, 5);
  });
  it('arrives at B, then walks on to C', () => {
    expect(at(1500)).toEqual({ from: 1, to: 2, mix: 0 });
    expect(at(1500 + 0.5 * 1100)).toMatchObject({ from: 1, to: 2 });
    expect(at(1500 + 0.5 * 1100).mix).toBeCloseTo(0.5, 5);
  });
  it('holds the last picture past the last chapter', () => {
    expect(at(9000)).toEqual({ from: 1, to: 2, mix: 1 });
  });
  it('rises monotonically through each transition', () => {
    let last = -1;
    for (let y = 500; y < 1500; y += 25) {
      const m = at(y).mix;
      expect(m).toBeGreaterThanOrEqual(last);
      last = m;
    }
    expect(last).toBeGreaterThan(0.99);
  });
  it('writes into the object it is given and tolerates a single chapter', () => {
    const out: Morph = { from: 3, to: 3, mix: 3 };
    expect(morphAt(centers, 100, out)).toBe(out);
    expect(morphAt([10], 50, out)).toEqual({ from: 0, to: 0, mix: 0 });
  });
});
