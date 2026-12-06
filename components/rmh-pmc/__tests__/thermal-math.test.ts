// @vitest-environment node
import { describe, expect, it } from 'vitest';
import { lissajous, thermalGlsl, thermalPalette, THERMAL_STOPS, trailDecay, trailSize } from '../motion/webgl/thermal-math';

describe('thermalPalette', () => {
  it('hits every stop exactly', () => {
    for (const s of THERMAL_STOPS) {
      const c = thermalPalette(s.at);
      s.rgb.forEach((v, i) => expect(c[i]).toBeCloseTo(v, 5));
    }
  });
  it('runs from black to near-white and brightens monotonically in luma', () => {
    const luma = (c: number[]) => 0.299 * c[0]! + 0.587 * c[1]! + 0.114 * c[2]!;
    expect(luma(thermalPalette(0))).toBe(0);
    expect(luma(thermalPalette(1))).toBeGreaterThan(0.9);
    let last = -1;
    for (let i = 0; i <= 20; i++) {
      const l = luma(thermalPalette(i / 20));
      expect(l).toBeGreaterThanOrEqual(last - 1e-9);
      last = l;
    }
  });
  it('is indigo, magenta and orange in the middle', () => {
    const [r1, , b1] = thermalPalette(0.27);
    expect(b1).toBeGreaterThan(r1);
    const [r2, g2, b2] = thermalPalette(0.52);
    expect(r2).toBeGreaterThan(g2 * 4);
    expect(b2).toBeGreaterThan(g2);
    const [r3, g3, b3] = thermalPalette(0.76);
    expect(r3).toBeGreaterThan(g3);
    expect(g3).toBeGreaterThan(b3);
  });
  it('clamps out-of-range input', () => {
    expect(thermalPalette(-3)).toEqual(thermalPalette(0));
    expect(thermalPalette(9)).toEqual(thermalPalette(1));
  });
  it('generates one blend per stop pair for the shader', () => {
    const glsl = thermalGlsl();
    expect(glsl).toContain('vec3 thermal(float l)');
    expect(glsl.match(/mix\(c, S/g)).toHaveLength(THERMAL_STOPS.length - 1);
  });
});

describe('lissajous', () => {
  it('stays inside the frame and keeps moving', () => {
    const p = { x: 0, y: 0 };
    const seen = new Set<string>();
    for (let t = 0; t < 120; t += 0.5) {
      lissajous(t, p);
      expect(p.x).toBeGreaterThan(0.1);
      expect(p.x).toBeLessThan(0.9);
      expect(p.y).toBeGreaterThan(0.1);
      expect(p.y).toBeLessThan(0.9);
      seen.add(`${p.x.toFixed(2)},${p.y.toFixed(2)}`);
    }
    expect(seen.size).toBeGreaterThan(100);
  });
  it('writes into the object it is given', () => {
    const out = { x: 0, y: 0 };
    expect(lissajous(1, out)).toBe(out);
  });
});

describe('trailDecay', () => {
  it('falls to 5% after 1.2 seconds however the frames are cut', () => {
    const after = (fps: number) => trailDecay(1 / fps) ** (1.2 * fps);
    expect(after(60)).toBeCloseTo(0.05, 4);
    expect(after(30)).toBeCloseTo(0.05, 4);
    expect(trailDecay(0)).toBe(1);
  });
});

describe('trailSize', () => {
  it('is half size on desktop, capped, and smaller on phones', () => {
    expect(trailSize(800, 400, false)).toEqual({ w: 400, h: 200 });
    expect(trailSize(2560, 1440, false).w).toBeLessThanOrEqual(768);
    const phone = trailSize(390, 844, true);
    expect(Math.max(phone.w, phone.h)).toBeLessThanOrEqual(320);
    expect(phone.w * phone.h).toBeLessThan(390 * 844 * 0.1);
  });
});
