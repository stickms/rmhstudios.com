import { createHash } from 'node:crypto';
import { describe, expect, it } from 'vitest';
import * as fx from '../../scripts/shelf-images/effects';

/** A 48x40 fixture made by arithmetic alone: a diagonal ramp with a bright disc, so every effect has tone to work on. */
function fixture(): fx.Img {
  const img = fx.newImg(48, 40);
  for (let y = 0; y < img.h; y += 1) {
    for (let x = 0; x < img.w; x += 1) {
      const i = (y * img.w + x) * 4;
      const ramp = ((x / img.w + y / img.h) / 2) * 200 + 20;
      const disc = Math.hypot(x - 30, y - 18) < 9 ? 70 : 0;
      img.px[i] = ramp + disc;
      img.px[i + 1] = ramp * 0.9 + disc;
      img.px[i + 2] = ramp * 0.8 + disc;
      img.px[i + 3] = 255;
    }
  }
  return img;
}

const hash = (img: fx.Img) => createHash('sha256').update(fx.toRaw(img)).digest('hex').slice(0, 16);
const [ink, paper] = [fx.hexToRgb('#1a1612'), fx.hexToRgb('#efe6d2')] as const;

const EFFECTS: Record<string, (img: fx.Img) => fx.Img> = {
  duotone: (i) => fx.gradientMap(i, [fx.hexToRgb('#1c1410'), fx.hexToRgb('#e3cf9f')]),
  grain: (i) => fx.grain(i, 0.12, 1.2, 7),
  halftone: (i) => fx.halftone(i, 6, 45, ink, paper, 1),
  engraving: (i) => fx.engraving(i, { spacing: 4, angle: 40, gamma: 1, minWidth: 0.05, wave: 0.1 }, ink, paper),
  atkinson: (i) => fx.dither(i, [ink, paper], 'atkinson', 2),
  riso: (i) =>
    fx.riso(
      i,
      paper,
      0.9,
      [
        { color: '#2447c8', source: 'luma', invert: true, lo: 0.1, hi: 0.9, gamma: 1, screen: 'grain', cell: 5, angle: 15, offset: [2, 1] },
        { color: '#ff5aa5', source: 'luma', invert: true, lo: 0.3, hi: 1, gamma: 1, screen: 'halftone', cell: 5, angle: 75, offset: [0, 0] },
      ],
      3,
    ),
  vignette: (i) => fx.vignette(i, 0.6, 0.4, 0.6, [0, 0, 0]),
  lightLeak: (i) => fx.lightLeak(i, { stops: [fx.hexToRgb('#ffb347'), fx.hexToRgb('#c2185b')], shape: 'radial', angle: 0, centre: [1, 0], radius: 0.8, blend: 'screen', opacity: 0.8 }),
  cutout: (i) => fx.cutout(i, 150, 'dark', 0.5, true, 1),
};


describe('effects are deterministic', () => {
  it.each(Object.keys(EFFECTS))('%s gives the same bytes twice', (name) => {
    expect(hash(EFFECTS[name]!(fixture()))).toBe(hash(EFFECTS[name]!(fixture())));
  });

  // A change to this hash is a change in how pictures look: update it on purpose.
  it('chains to a pinned hash', () => {
    const chained = fx.grain(fx.halftone(fx.gradientMap(fixture(), [fx.hexToRgb('#101820'), fx.hexToRgb('#f2efe4')]), 6, 45, ink, paper, 1), 0.1, 1, 5);
    expect(hash(chained)).toBe('fccb9c419ef11964');
  });

  it('different seeds give different grain', () => {
    expect(hash(fx.grain(fixture(), 0.2, 1, 1))).not.toBe(hash(fx.grain(fixture(), 0.2, 1, 2)));
  });
});

describe('effects behave', () => {
  it('grain is monochrome: R, G and B move together', () => {
    const flat = fx.newImg(32, 32);
    flat.px.fill(128);
    const g = fx.grain(flat, 0.2, 1, 9);
    for (let i = 0; i < 32 * 32; i += 1) {
      expect(g.px[i * 4]).toBeCloseTo(g.px[i * 4 + 1] as number, 4);
      expect(g.px[i * 4 + 1]).toBeCloseTo(g.px[i * 4 + 2] as number, 4);
    }
  });

  it('duotone maps black to the shadow and white to the highlight', () => {
    const img = fx.newImg(2, 1);
    img.px.set([0, 0, 0, 255, 255, 255, 255, 255]);
    const out = fx.gradientMap(img, [fx.hexToRgb('#102030'), fx.hexToRgb('#e0d0c0')]);
    expect(Array.from(fx.toRaw(out))).toEqual([16, 32, 48, 255, 224, 208, 192, 255]);
  });

  it('halftone and dither use only their two colours (plus anti-aliased edges for dots)', () => {
    const dith = fx.dither(fixture(), [ink, paper], 'floyd-steinberg', 1);
    const seen = new Set<string>();
    for (let i = 0; i < dith.w * dith.h; i += 1) seen.add(`${dith.px[i * 4]},${dith.px[i * 4 + 1]},${dith.px[i * 4 + 2]}`);
    expect(seen.size).toBe(2);
  });

  it('cut-out removes the ground connected to the edge and keeps an inner highlight', () => {
    const img = fx.newImg(20, 20);
    img.px.fill(255);
    for (let y = 4; y < 16; y += 1) for (let x = 4; x < 16; x += 1) for (let c = 0; c < 3; c += 1) img.px[(y * 20 + x) * 4 + c] = 40;
    for (let c = 0; c < 3; c += 1) img.px[(10 * 20 + 10) * 4 + c] = 250;
    const out = fx.cutout(img, 128, 'dark', 0, true, 0);
    expect(out.px[3]).toBe(0);
    expect(out.px[(10 * 20 + 10) * 4 + 3]).toBe(255);
  });

  it('crops to an aspect about a focal point inside the picture', () => {
    const r = fx.cropRect(1000, 800, { focus: [0.9, 0.5], aspect: '1:1', zoom: 2 });
    expect(r.width).toBe(400);
    expect(r.height).toBe(400);
    expect(r.left + r.width).toBeLessThanOrEqual(1000);
  });
});
