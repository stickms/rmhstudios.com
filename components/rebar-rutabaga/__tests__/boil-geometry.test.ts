import { describe, expect, it } from 'vitest';
import { polygonCss } from '@/lib/rebar-rutabaga/organic';
import { polygonPoints } from '../motion/boil-geometry';

describe('polygonPoints', () => {
  it('reads percent pairs', () => {
    expect(polygonPoints('polygon(10% 20%, 30.5% 40%)')).toEqual([10, 20, 30.5, 40]);
  });

  it('reads a bare zero, which CSS allows and the organic outlines write', () => {
    expect(polygonPoints('polygon(0 59.9%, 50% 0, -0 1%)')).toEqual([0, 59.9, 50, 0, -0, 1]);
  });

  it('refuses other units, which the worker cannot place', () => {
    expect(polygonPoints('polygon(10px 20%)')).toBeNull();
    expect(polygonPoints('circle(50%)')).toBeNull();
  });

  // House's colour fields hand both outlines of every lump to the boil worker; a lump it cannot read falls back to a
  // CSS clip-path morph, which re-rasters its layer every frame.
  it('reads both outlines of every House lump', () => {
    for (let i = 0; i < 12; i++) {
      const a = polygonPoints(polygonCss({ seed: 7300 + i * 13, points: 96, roughness: 0.22, spikes: 0.09 }));
      const b = polygonPoints(polygonCss({ seed: 7300 + i * 13, points: 96, roughness: 0.22, spikes: 0.09, t: 0.9 }));
      expect(a?.length, `lump ${i}`).toBe(192);
      expect(b?.length, `lump ${i}`).toBe(192);
    }
  });
});
