import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import {
  BAR_MAP_WIDTH,
  GLASS_PRESETS,
  bezelMap,
  bucket,
  glassKey,
  sdRoundRect,
  squircleSlope,
} from '../glass/displacement';
import type { GlassPreset } from '../glass/displacement';

const px = (m: ReturnType<typeof bezelMap>, i: number, j: number) => {
  const k = (j * m.width + i) * 4;
  return [m.data[k]!, m.data[k + 1]!, m.data[k + 2]!, m.data[k + 3]!] as const;
};

describe('bezelMap', () => {
  const pill = bezelMap({ width: 160, height: 48, radius: 24, bezel: 14, dpr: 2 });
  const circle = bezelMap({ width: 44, height: 44, radius: 22, bezel: 13.2, dpr: 1 });

  it('has one RGBA pixel per device pixel', () => {
    expect(pill.width).toBe(320);
    expect(pill.height).toBe(96);
    expect(pill.data.length).toBe(320 * 96 * 4);
  });

  it('is neutral on the flat top: the centre never moves', () => {
    for (const [i, j] of [
      [160, 48],
      [80, 48],
      [240, 48],
      [160, 40],
    ] as const)
      expect(px(pill, i, j)).toEqual([128, 128, 128, 255]);
    expect(px(circle, 22, 22)).toEqual([128, 128, 128, 255]);
  });

  it('is mirror-symmetric across both axes', () => {
    const { width: W, height: H } = pill;
    for (let j = 0; j < H; j += 3)
      for (let i = 0; i < W; i += 3) {
        const [r, g] = px(pill, i, j);
        const [rx, gx] = px(pill, W - 1 - i, j);
        const [ry, gy] = px(pill, i, H - 1 - j);
        // Mirrored in x: the x offset flips sign, the y offset is the same. Rounding allows 1 step.
        expect(Math.abs(r - 128 + (rx - 128))).toBeLessThanOrEqual(1);
        expect(Math.abs(g - gx)).toBeLessThanOrEqual(1);
        expect(Math.abs(g - 128 + (gy - 128))).toBeLessThanOrEqual(1);
        expect(Math.abs(r - ry)).toBeLessThanOrEqual(1);
      }
  });

  it('bends inward at the rim, and never by more than 127 per channel or in length', () => {
    let maxLen = 0;
    for (let k = 0; k < pill.data.length; k += 4) {
      const dx = pill.data[k]! - 128;
      const dy = pill.data[k + 1]! - 128;
      expect(Math.abs(dx)).toBeLessThanOrEqual(127);
      expect(Math.abs(dy)).toBeLessThanOrEqual(127);
      expect(pill.data[k + 2]).toBe(128);
      expect(pill.data[k + 3]).toBe(255);
      maxLen = Math.max(maxLen, Math.hypot(dx, dy));
    }
    // Each channel rounds to the nearest step, so the length may exceed 127 by at most half a step per channel.
    expect(maxLen).toBeLessThanOrEqual(127 + Math.SQRT1_2);
    expect(maxLen).toBeGreaterThan(100);
    // Left rim, middle row: samples from further right (inward), so R is above neutral.
    const [r, g] = px(pill, 1, 48);
    expect(r).toBeGreaterThan(200);
    expect(Math.abs(g - 128)).toBeLessThanOrEqual(2);
    // Top rim, middle column: samples from below.
    expect(px(pill, 160, 1)[1]).toBeGreaterThan(200);
  });

  it('only bends inside the bezel band', () => {
    // 20 CSS px in from the left edge on the middle row: past the 14px bezel.
    expect(px(pill, 40, 48)).toEqual([128, 128, 128, 255]);
  });

  it('decreases with depth into the bezel (the squircle slope)', () => {
    expect(squircleSlope(0.1)).toBeGreaterThan(squircleSlope(0.5));
    expect(squircleSlope(0.5)).toBeGreaterThan(squircleSlope(0.9));
    expect(squircleSlope(1)).toBe(0);
  });

  it('keeps a square corner square (per-corner radii)', () => {
    expect(sdRoundRect(-10, -5, 10, 5, [0, 5, 5, 0])).toBeCloseTo(0);
    expect(sdRoundRect(10, -5, 10, 5, [0, 5, 5, 0])).toBeGreaterThan(0);
  });

  it('bends a bar along one edge only, independent of its length', () => {
    const top = bezelMap({ width: 1600, height: 60, radius: 0, bezel: 16, dpr: 1, edges: 'bottom' });
    expect(top.width).toBe(BAR_MAP_WIDTH);
    expect(px(top, 0, 5)).toEqual([128, 128, 128, 255]);
    const [r, g] = px(top, 0, 59);
    expect(r).toBe(128);
    expect(g).toBeLessThan(60);
    const rail = bezelMap({ width: 1600, height: 68, radius: 0, bezel: 16, dpr: 1, edges: 'top' });
    expect(px(rail, 1, 0)[1]).toBeGreaterThan(196);
    expect(px(rail, 1, 60)).toEqual([128, 128, 128, 255]);
  });
});

describe('glassKey', () => {
  it('rounds sizes up to the preset bucket, so nearby sizes share a filter', () => {
    expect(bucket(47.2, 2)).toBe(48);
    expect(bucket(48, 2)).toBe(48);
    expect(bucket(48.01, 2)).toBe(50);
    expect(glassKey(159.3, 47.6, 24, 'control')).toBe(glassKey(160, 48, 24, 'control'));
    expect(glassKey(161, 48, 24, 'control')).not.toBe(glassKey(160, 48, 24, 'control'));
  });

  it('buckets the rail flag by 8px, so a changing readout does not rebuild its filter', () => {
    expect(glassKey(121, 26, [0, 13, 13, 0], 'flag')).toBe(glassKey(127.5, 26, [0, 13, 13, 0], 'flag'));
    expect(glassKey(129, 26, [0, 13, 13, 0], 'flag')).not.toBe(glassKey(127.5, 26, [0, 13, 13, 0], 'flag'));
  });

  it('leaves a bar length out of the key', () => {
    expect(glassKey(1280, 60, 0, 'bar-top')).toBe(glassKey(2000, 60, 0, 'bar-top'));
    expect(glassKey(1280, 60, 0, 'bar-top')).not.toBe(glassKey(1280, 60, 0, 'bar-bottom'));
  });

  it('separates presets, radii and pixel ratios, and is a safe id', () => {
    const keys = new Set<string>();
    for (const p of Object.keys(GLASS_PRESETS) as GlassPreset[]) keys.add(glassKey(100, 44, 22, p));
    expect(keys.size).toBe(Object.keys(GLASS_PRESETS).length);
    expect(glassKey(44, 44, 22, 'control', 1)).not.toBe(glassKey(44, 44, 22, 'control', 2));
    expect(glassKey(44, 44, 999, 'control')).toBe(glassKey(44, 44, 22, 'control'));
    for (const k of keys) expect(k).toMatch(/^[a-z0-9-]+$/);
    expect(glassKey(44, 44, 22, 'control', 1.5)).toMatch(/^[a-z0-9-]+$/);
  });

  it('keeps aberration to the hero CTA only', () => {
    for (const [name, p] of Object.entries(GLASS_PRESETS)) expect(p.aberration > 0).toBe(name === 'cta-hero');
  });
});

describe('the capsule kind (the bottom bar)', () => {
  const css = readFileSync(new URL('../styles/glass.css', import.meta.url), 'utf8');
  it('holds the glass at 0.84 or above, with a full radius and no sheen', () => {
    const rule = /\.rc-glass--capsule \{([^}]*)\}/.exec(css)?.[1] ?? '';
    expect(Number(/--rc-glass-a: ([\d.]+)/.exec(rule)?.[1])).toBeGreaterThanOrEqual(0.84);
    expect(rule).toContain('border-radius: 999px');
    expect(css).toMatch(/\.rc-glass--capsule::after \{\s*display: none/);
  });
  it('is left out of the liquid squash and lift, as the bars and fields are', () => {
    // The transition rule, the press and the hover each name it beside the bars and the fields.
    const named = css.split('.rc-glass--bar, .rc-glass--capsule, .rc-glass--field').length - 1;
    expect(named).toBeGreaterThanOrEqual(3);
  });
  it('has a rim: a 1px line in the ground edge ink and a 1px halo of the other ground outside it', () => {
    const rule = /\.rc-glass--capsule \{([^}]*)\}/.exec(css)?.[1] ?? '';
    expect(rule).toContain('0 0 0 1px var(--rc-gl-edge)');
    expect(rule).toContain('0 0 0 2px var(--rc-cap-halo)');
    expect(css).toMatch(/\.rc-rail\[data-rc-ground='deep'\] \.rc-glass\.rc-glass--capsule \{\s*--rc-cap-halo/);
  });
});

describe('the type weights of the chrome and the core sheet', () => {
  const read = (f: string) => readFileSync(new URL(`../styles/${f}`, import.meta.url), 'utf8');
  it('use only 400, 500, 560 and 600', () => {
    for (const f of ['core.css', 'chrome.css', 'glass.css', 'status.css']) {
      const weights = [...read(f).matchAll(/font-weight:\s*(\d+)/g)].map((m) => Number(m[1]));
      for (const w of weights) expect([400, 500, 560, 600], `${f}: ${w}`).toContain(w);
    }
  });
});
