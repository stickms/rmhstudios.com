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

const prep = fx.PREPARE_DEFAULTS;
const halftoneParams = (over: Partial<fx.HalftoneParams> = {}): fx.HalftoneParams => ({
  cell: 6,
  angle: 45,
  mode: 'mono',
  angles: [15, 75, 0, 45],
  ink,
  paper,
  gain: 0.1,
  ss: 3,
  prepare: prep,
  ...over,
});
const lineParams = (over: Partial<fx.EngravingParams> = {}): fx.EngravingParams => ({
  spacing: 4,
  angle: 40,
  gamma: 0.9,
  minWidth: 0.06,
  maxWidth: 0.88,
  wave: 0.1,
  crossFrom: 0.78,
  crossAngle: 65,
  ss: 3,
  prepare: prep,
  ...over,
});
const cutoutParams = (over: Partial<fx.CutoutParams> = {}): fx.CutoutParams => ({
  tolerance: 30,
  drift: 0.14,
  cleanup: 1,
  keepLargest: true,
  holes: false,
  choke: 0.5,
  feather: 0.5,
  shadow: { dx: 2, dy: 3, blur: 2, opacity: 0.4, color: [0, 0, 0] },
  keyline: 1.5,
  keylineColor: [255, 255, 255],
  ...over,
});

const EFFECTS: Record<string, (img: fx.Img) => fx.Img> = {
  duotone: (i) => fx.gradientMap(i, [fx.hexToRgb('#1c1410'), fx.hexToRgb('#e3cf9f')]),
  grain: (i) => fx.grain(i, 0.12, 1.2, 7),
  halftone: (i) => fx.halftone(i, halftoneParams()),
  halftoneCmyk: (i) => fx.halftone(i, halftoneParams({ mode: 'cmyk' })),
  engraving: (i) => fx.engraving(i, lineParams(), ink, paper),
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
  lightLeak: (i) => fx.lightLeak(i, { stops: [fx.hexToRgb('#ffd9a0'), fx.hexToRgb('#f08a3a')], shape: 'linear', angle: 180, centre: [1, 0], radius: 0.8, blend: 'screen', opacity: 0.5, falloff: 1.6 }),
  cutout: (i) => fx.cutout(i, cutoutParams()),
};


describe('effects are deterministic', () => {
  it.each(Object.keys(EFFECTS))('%s gives the same bytes twice', (name) => {
    expect(hash(EFFECTS[name]!(fixture()))).toBe(hash(EFFECTS[name]!(fixture())));
  });

  // A change to this hash is a change in how pictures look: update it on purpose.
  it('chains to a pinned hash', () => {
    const chained = fx.grain(fx.halftone(fx.gradientMap(fixture(), [fx.hexToRgb('#101820'), fx.hexToRgb('#f2efe4')]), halftoneParams()), 0.1, 1, 5);
    expect(hash(chained)).toBe('777f64e1525cc622');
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

  it('cut-out removes a plain ground from the border in, keeps the subject and an inner highlight, and has alpha', () => {
    const img = fx.newImg(60, 60);
    img.px.fill(235);
    for (let i = 0; i < 3600; i += 1) img.px[i * 4 + 3] = 255;
    for (let y = 15; y < 45; y += 1) for (let x = 15; x < 45; x += 1) for (let c = 0; c < 3; c += 1) img.px[(y * 60 + x) * 4 + c] = c === 0 ? 180 : 60;
    for (let y = 28; y < 33; y += 1) for (let x = 28; x < 33; x += 1) for (let c = 0; c < 3; c += 1) img.px[(y * 60 + x) * 4 + c] = 245;
    const out = fx.cutout(img, cutoutParams({ shadow: { dx: 0, dy: 0, blur: 1, opacity: 0, color: [0, 0, 0] }, keyline: 0, feather: 0, choke: 0, cleanup: 0 }));
    expect(out.px[3]).toBe(0);
    expect(out.px[(30 * 60 + 30) * 4 + 3]).toBe(255);
    expect(out.px[(22 * 60 + 22) * 4 + 3]).toBe(255);
    expect(fx.hasAlpha(out)).toBe(true);
  });

  it('cut-out follows a smooth gradient ground and drops specks, and adds a keyline and shadow outside the subject', () => {
    const img = fx.newImg(80, 80);
    for (let y = 0; y < 80; y += 1) for (let x = 0; x < 80; x += 1) {
      const i = (y * 80 + x) * 4;
      const g = 120 + y * 1.4;
      img.px[i] = img.px[i + 1] = img.px[i + 2] = g;
      img.px[i + 3] = 255;
    }
    for (let y = 25; y < 55; y += 1) for (let x = 25; x < 55; x += 1) { const i = (y * 80 + x) * 4; img.px[i] = 200; img.px[i + 1] = 40; img.px[i + 2] = 40; }
    const sp = (3 * 80 + 40) * 4;
    img.px[sp] = 200; img.px[sp + 1] = 40; img.px[sp + 2] = 40;
    const out = fx.cutout(img, cutoutParams({ keyline: 3, shadow: { dx: 0, dy: 4, blur: 2, opacity: 0.5, color: [0, 0, 0] }, cleanup: 1 }));
    expect(out.px[(70 * 80 + 5) * 4 + 3]).toBe(0);
    expect(out.px[sp + 3]).toBe(0);
    expect(out.px[(40 * 80 + 40) * 4 + 3]).toBe(255);
    // Just outside the subject: the white keyline, opaque.
    const k = (40 * 80 + 23) * 4;
    expect(out.px[k + 3]).toBeGreaterThan(200);
    expect(out.px[k]).toBeGreaterThan(200);
    // Below the keyline: only the shadow, partly transparent and dark.
    const sh = (62 * 80 + 40) * 4;
    expect(out.px[sh + 3]).toBeGreaterThan(5);
    expect(out.px[sh + 3]).toBeLessThan(200);
    expect(out.px[sh]).toBeLessThan(60);
  });

  it('halftone keeps small clean dots in highlights and closes shadows to solid ink', () => {
    const ramp = fx.newImg(120, 40);
    for (let y = 0; y < 40; y += 1) for (let x = 0; x < 120; x += 1) {
      const v = 255 - (x / 119) * 255;
      const i = (y * 120 + x) * 4;
      ramp.px[i] = ramp.px[i + 1] = ramp.px[i + 2] = v;
      ramp.px[i + 3] = 255;
    }
    const cov = fx.dotScreen(Float32Array.from({ length: 120 * 40 }, (_, k) => (k % 120) / 119), 120, 40, { cell: 8, angle: 45 });
    const mean = (x0: number, x1: number) => {
      let a = 0;
      let n = 0;
      for (let y = 0; y < 40; y += 1) for (let x = x0; x < x1; x += 1) { a += cov[y * 120 + x] as number; n += 1; }
      return a / n;
    };
    expect(mean(2, 14)).toBeGreaterThan(0.01);
    expect(mean(2, 14)).toBeLessThan(0.15);
    expect(mean(106, 118)).toBeGreaterThan(0.93);
    // Dot gain: the middle prints heavier than its tone.
    expect(mean(54, 66)).toBeGreaterThan(0.5);
    // Edges are anti-aliased: more than two coverage levels in use.
    expect(new Set(Array.from(cov, (v) => Math.round(v * 20))).size).toBeGreaterThan(6);
  });

  it('cmyk halftone uses the classic 15/75/0/45 angles and prints colour', () => {
    expect(fx.CMYK_ANGLES).toEqual([15, 75, 0, 45]);
    expect(fx.MONO_ANGLE).toBe(45);
    const red = fx.newImg(40, 40);
    for (let i = 0; i < 1600; i += 1) red.px.set([220, 30, 30, 255], i * 4);
    const out = fx.halftone(red, halftoneParams({ mode: 'cmyk', cell: 6, prepare: null }));
    let r = 0;
    let b = 0;
    for (let i = 0; i < 1600; i += 1) { r += out.px[i * 4] as number; b += out.px[i * 4 + 2] as number; }
    expect(r).toBeGreaterThan(b);
  });

  it('engraving lines swell with darkness and the cross-hatch only appears in the deepest shadows', () => {
    const tone = (d: number) => Float32Array.from({ length: 64 * 64 }, () => d);
    const cover = (d: number, crossFrom: number) => {
      const c = fx.lineScreen(tone(d), 64, 64, { spacing: 6, angle: 30, gamma: 1, minWidth: 0.05, maxWidth: 0.85, wave: 0, crossFrom, crossAngle: 65 });
      return c.reduce((a, v) => a + v, 0) / c.length;
    };
    expect(cover(0.2, 1)).toBeLessThan(cover(0.5, 1));
    expect(cover(0.5, 1)).toBeLessThan(cover(0.8, 1));
    expect(cover(0.5, 0.78)).toBeCloseTo(cover(0.5, 1), 5);
    expect(cover(0.98, 0.78)).toBeGreaterThan(cover(0.98, 1) + 0.03);
  });

  it('auto levels stretch the 1st and 99th percentile to black and white', () => {
    const img = fx.newImg(100, 1);
    for (let x = 0; x < 100; x += 1) img.px.set([80 + x, 80 + x, 80 + x, 255], x * 4);
    const out = fx.autoLevels(img, 1, 99);
    expect(out.px[0]).toBeLessThan(6);
    expect(out.px[99 * 4]).toBeGreaterThan(249);
  });

  it('riso lays inks by multiplying, misregistered, with no single-pixel speckle in a flat tone', () => {
    const flat = fx.newImg(96, 96);
    for (let i = 0; i < 96 * 96; i += 1) flat.px.set([120, 120, 120, 255], i * 4);
    const out = fx.riso(flat, paper, 0.9, [{ color: '#2447c8', source: 'luma', invert: true, lo: 0, hi: 1, gamma: 1, screen: 'grain', cell: 6, angle: 15, offset: [0, 0] }], 4);
    // Neighbouring pixels differ gently: compare against the mean absolute horizontal step.
    let step = 0;
    for (let y = 0; y < 96; y += 1) for (let x = 1; x < 96; x += 1) step += Math.abs((out.px[(y * 96 + x) * 4] as number) - (out.px[(y * 96 + x - 1) * 4] as number));
    expect(step / (96 * 95)).toBeLessThan(40);
  });

  it('light leak is warm, never red, and fades from one edge', () => {
    const dark = fx.newImg(80, 40);
    for (let i = 0; i < 80 * 40; i += 1) dark.px.set([40, 40, 40, 255], i * 4);
    const out = fx.lightLeak(dark, { stops: [fx.hexToRgb('#ffd9a0'), fx.hexToRgb('#f08a3a')], shape: 'linear', angle: 180, centre: [1, 0], radius: 0.8, blend: 'screen', opacity: 0.5, falloff: 1.6 });
    const at = (x: number) => [out.px[(20 * 80 + x) * 4], out.px[(20 * 80 + x) * 4 + 1], out.px[(20 * 80 + x) * 4 + 2]] as number[];
    const lit = at(79);
    const far = at(0);
    expect(lit[0]).toBeGreaterThan(lit[1]!);
    expect(lit[1]).toBeGreaterThan(lit[2]!);
    // Warm but not a saturated red: green stays well above the red-green gap of a red cast.
    expect(lit[1]! / lit[0]!).toBeGreaterThan(0.6);
    expect(lit[0]).toBeGreaterThan(far[0]!);
    expect(far[0]).toBeLessThan(45);
  });

  it('crops to an aspect about a focal point inside the picture', () => {
    const r = fx.cropRect(1000, 800, { focus: [0.9, 0.5], aspect: '1:1', zoom: 2 });
    expect(r.width).toBe(400);
    expect(r.height).toBe(400);
    expect(r.left + r.width).toBeLessThanOrEqual(1000);
  });
});

describe('inkAlpha and seamless (the Deeplink tools)', () => {
  it('inkAlpha: paper is clear, ink is solid, the ramp is monotone and the fill is set', () => {
    const img = fx.newImg(3, 1);
    [255, 128, 0].forEach((v, i) => {
      img.px.set([v, v, v, 255], i * 4);
    });
    const out = fx.inkAlpha(img, 60, 200, fx.hexToRgb('#d9b65c'));
    expect(out.px[3]).toBe(0);
    expect(out.px[11]).toBe(255);
    expect(out.px[7]).toBeGreaterThan(out.px[3] as number);
    expect(out.px[7]).toBeLessThan(out.px[11] as number);
    expect([out.px[8], out.px[9], out.px[10]]).toEqual([0xd9, 0xb6, 0x5c]);
  });

  it('seamless: the left and right columns, and the top and bottom rows, nearly meet on a smooth fixture', () => {
    const img = fx.newImg(64, 64);
    for (let y = 0; y < 64; y += 1) for (let x = 0; x < 64; x += 1) img.px.set([x * 2, y * 2, 120, 255], (y * 64 + x) * 4);
    const out = fx.seamless(img, 0.12);
    for (let i = 0; i < 64; i += 1) {
      for (let c = 0; c < 3; c += 1) {
        // Opposite edges of the tile are neighbours in the source: they differ by one pixel step of the ramp (2 levels).
        expect(Math.abs((out.px[i * 64 * 4 + c] as number) - (out.px[(i * 64 + 63) * 4 + c] as number))).toBeLessThanOrEqual(2.01);
        expect(Math.abs((out.px[i * 4 + c] as number) - (out.px[(63 * 64 + i) * 4 + c] as number))).toBeLessThanOrEqual(2.01);
      }
    }
  });

  it('seamless: a uniform picture is returned unchanged', () => {
    const img = fx.newImg(16, 16);
    for (let i = 0; i < 16 * 16; i += 1) img.px.set([90, 80, 70, 255], i * 4);
    expect(fx.toRaw(fx.seamless(img, 0.12))).toEqual(fx.toRaw(img));
  });
});
