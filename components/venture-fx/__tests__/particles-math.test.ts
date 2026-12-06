import { describe, expect, it } from 'vitest';
import {
  coverCrop,
  morphAt,
  PARTICLES_DESKTOP,
  PARTICLES_PHONE,
  particleCount,
  particleGrid,
  sampleColors,
} from '../webgl/particles-math';

describe('particle sampling', () => {
  it('budgets fewer particles on phones and honours density within bounds', () => {
    expect(particleCount(false)).toBe(PARTICLES_DESKTOP);
    expect(particleCount(true)).toBe(PARTICLES_PHONE);
    expect(particleCount(false, 0.5)).toBe(PARTICLES_DESKTOP / 2);
    expect(particleCount(false, 100)).toBe(PARTICLES_DESKTOP * 1.5);
    expect(particleCount(false, Number.NaN)).toBe(PARTICLES_DESKTOP);
  });

  it('lays a grid of about the budget at the picture aspect', () => {
    for (const aspect of [16 / 9, 4 / 3, 1, 3 / 4]) {
      const { cols, rows } = particleGrid(40000, aspect);
      expect(Math.abs(cols * rows - 40000) / 40000).toBeLessThan(0.02);
      expect(cols / rows).toBeCloseTo(aspect, 1);
    }
    expect(particleGrid(0)).toEqual({ cols: 2, rows: 1 });
  });

  it('centre-crops a picture to the grid aspect', () => {
    expect(coverCrop(1920, 1080, 16 / 9)).toEqual({ x: 0, y: 0, w: 1920, h: 1080 });
    const wide = coverCrop(2000, 1000, 1);
    expect(wide).toEqual({ x: 500, y: 0, w: 1000, h: 1000 });
    const tall = coverCrop(1000, 2000, 2);
    expect(tall.x).toBe(0);
    expect(tall.h).toBe(500);
    expect(tall.y).toBe(750);
  });

  it('takes one lifted colour per particle from RGBA pixels', () => {
    const px = new Uint8ClampedArray([0, 128, 255, 255, 255, 255, 255, 0]);
    const out = sampleColors(px, 2);
    expect(out).toHaveLength(6);
    expect(out[0]).toBe(0);
    expect(out[2]).toBe(255); // a full channel stays full (clamped after the gain)
    expect(out[1]).toBeGreaterThan(128); // mid tones are lifted
    expect(Array.from(sampleColors(px, 2, 1, 1))).toEqual([0, 128, 255, 255, 255, 255]);
  });

  it('pads missing pixels with black instead of NaN', () => {
    expect(Array.from(sampleColors(new Uint8ClampedArray(4), 2))).toEqual([0, 0, 0, 0, 0, 0]);
  });
});

describe('morphAt', () => {
  const out = { from: 0, to: 0, mix: 0 };
  it('holds while a chapter is centred and blends over the middle of the gap', () => {
    const c = [100, 900, 1700];
    expect(morphAt(c, 100, out)).toEqual({ from: 0, to: 1, mix: 0 });
    expect(morphAt(c, 300, out).mix).toBe(0);
    expect(morphAt(c, 500, out).mix).toBeCloseTo(0.5, 9);
    expect(morphAt(c, 900, out)).toEqual({ from: 1, to: 2, mix: 0 });
    expect(morphAt(c, 1700, out)).toEqual({ from: 1, to: 2, mix: 1 });
  });
  it('handles a single chapter', () => {
    expect(morphAt([500], 0, out)).toEqual({ from: 0, to: 0, mix: 0 });
  });
});
