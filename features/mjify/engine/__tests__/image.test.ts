import { describe, expect, it } from 'vitest';
import {
  applyCrop,
  cropRect,
  decodeAssignments,
  defaultPresetName,
  encodeAssignments,
  gifFileName,
  isPermutation,
  nextVersionName,
  overlapPreview,
  resampleLanczos3,
  rgbToRgba,
  scaleProximity,
} from '../image';
import type { RgbImage } from '../types';

function solid(width: number, height: number, rgb: [number, number, number]): RgbImage {
  const data = new Uint8Array(width * height * 3);
  for (let i = 0; i < width * height; i++) data.set(rgb, i * 3);
  return { width, height, data };
}

describe('cropRect', () => {
  it('centers a landscape image at fit', () => {
    expect(cropRect(300, 200, { x: 0, y: 0, scale: 1 })).toEqual({ x0: 50, y0: 0, size: 200 });
  });

  it('computes the scale division in f32', () => {
    expect(cropRect(300, 300, { x: 1, y: -1, scale: 1.2 })).toEqual({ x0: 51, y0: 0, size: 249 });
  });

  it('cropRect clamps a 1x1 image', () => {
    for (const crop of [
      { x: 0, y: 0, scale: 1 },
      { x: 1, y: -1, scale: 5 },
      { x: -3, y: 9, scale: 0.2 },
    ]) {
      expect(cropRect(1, 1, crop)).toEqual({ x0: 0, y0: 0, size: 1 });
    }
  });

  it('starts at the edge for a NaN offset and clamps an infinite one, as the reference does', () => {
    // 20 x 10 at scale 1: a 10 px crop with 10 px of horizontal travel; 10 x 20 for the vertical case.
    expect(cropRect(20, 10, { x: NaN, y: 0, scale: 1 })).toEqual({ x0: 0, y0: 0, size: 10 });
    expect(cropRect(20, 10, { x: -Infinity, y: 0, scale: 1 })).toEqual({ x0: 0, y0: 0, size: 10 });
    expect(cropRect(20, 10, { x: Infinity, y: 0, scale: 1 })).toEqual({ x0: 10, y0: 0, size: 10 });
    expect(cropRect(10, 20, { x: 0, y: NaN, scale: 1 })).toEqual({ x0: 0, y0: 0, size: 10 });
    expect(cropRect(10, 20, { x: 0, y: Infinity, scale: 1 })).toEqual({ x0: 0, y0: 10, size: 10 });
  });

  it('never zooms out below fit', () => {
    expect(cropRect(100, 100, { x: 0, y: 0, scale: 0.3 })).toEqual({ x0: 0, y0: 0, size: 100 });
  });
});

describe('resampleLanczos3', () => {
  it('returns a uniform image unchanged', () => {
    const image = solid(40, 40, [10, 200, 77]);
    const out = resampleLanczos3(image, 0, 0, 40, 16);
    for (let i = 0; i < 16 * 16; i++) expect([...out.subarray(i * 3, i * 3 + 3)]).toEqual([10, 200, 77]);
    const up = resampleLanczos3(image, 0, 0, 40, 100);
    for (let i = 0; i < 100 * 100; i++) expect([...up.subarray(i * 3, i * 3 + 3)]).toEqual([10, 200, 77]);
  });

  it('averages a 1-px checkerboard on a 256 to 128 downscale', () => {
    const size = 256;
    const data = new Uint8Array(size * size * 3);
    for (let y = 0; y < size; y++) {
      for (let x = 0; x < size; x++) {
        const v = (x + y) & 1 ? 255 : 0;
        data.fill(v, (y * size + x) * 3, (y * size + x) * 3 + 3);
      }
    }
    const out = resampleLanczos3({ width: size, height: size, data }, 0, 0, size, 128);
    for (let y = 8; y < 120; y++) {
      for (let x = 8; x < 120; x++) {
        const v = out[(y * 128 + x) * 3]!;
        expect(Math.min(Math.abs(v - 127), Math.abs(v - 128))).toBeLessThanOrEqual(2);
      }
    }
  });

  it('reads only the crop square', () => {
    const image = solid(20, 10, [0, 0, 0]);
    for (let y = 0; y < 10; y++) for (let x = 10; x < 20; x++) image.data.set([255, 255, 255], (y * 20 + x) * 3);
    const out = resampleLanczos3(image, 10, 0, 10, 5);
    expect(out.every((v) => v === 255)).toBe(true);
  });
});

describe('applyCrop', () => {
  it('returns an equal copy when the crop already has the target side', () => {
    const image = solid(8, 8, [1, 2, 3]);
    image.data[5] = 99;
    const out = applyCrop(image, { x: 0, y: 0, scale: 1 }, 8);
    expect(out).toEqual(image.data);
    expect(out).not.toBe(image.data);
  });
});

describe('overlapPreview', () => {
  it('keeps two equal flat images flat', () => {
    const a = new Uint8Array(64 * 64 * 3).fill(120);
    expect(overlapPreview(a, a.slice(), 64).every((v) => v === 120)).toBe(true);
  });

  it('adds both high-pass layers at half strength', () => {
    const side = 16;
    const a = new Uint8Array(side * side * 3).fill(100);
    const b = new Uint8Array(side * side * 3).fill(100);
    const mid = (8 * side + 8) * 3;
    a.fill(200, mid, mid + 3);
    const out = overlapPreview(a, b, side);
    expect(out[mid]!).toBeGreaterThan(100);
    expect(out[mid]!).toBeLessThan(200);
  });
});

describe('rgbToRgba', () => {
  it('adds an opaque alpha', () => {
    expect([...rgbToRgba(new Uint8Array([1, 2, 3, 4, 5, 6]))]).toEqual([1, 2, 3, 255, 4, 5, 6, 255]);
  });
});

describe('names', () => {
  it('defaultPresetName strips the extension and bounds the length', () => {
    expect(defaultPresetName('photo.final.png')).toBe('photo.final');
    expect(defaultPresetName('.hidden')).toBe('.hidden');
    expect(defaultPresetName('')).toBe('untitled');
    expect(defaultPresetName('a'.repeat(30))).toBe('a'.repeat(20));
    expect(defaultPresetName('x'.repeat(30) + '.png')).toBe('x'.repeat(20));
  });

  it('nextVersionName counts up', () => {
    expect(nextVersionName('x')).toBe('x v2');
    expect(nextVersionName('x v2')).toBe('x v3');
    expect(nextVersionName('x vbar')).toBe('x vbar v2');
  });

  it('gifFileName replaces unsafe characters', () => {
    expect(gifFileName('a/b:c', true)).toBe('unmjify_a_b_c.gif');
    expect(gifFileName('ok name-1.x', false)).toBe('mjify_ok name-1.x.gif');
  });
});

describe('scaleProximity', () => {
  it('truncates against the 128 baseline', () => {
    expect(scaleProximity(13, 256)).toBe(6);
    expect(scaleProximity(13, 64)).toBe(26);
    expect(scaleProximity(13, 128)).toBe(13);
  });
});

describe('assignments', () => {
  it('round-trips a random permutation of 65536', () => {
    const n = 65536;
    const a = new Uint32Array(n);
    for (let i = 0; i < n; i++) a[i] = i;
    let seed = 12345;
    for (let i = n - 1; i > 0; i--) {
      seed = (Math.imul(seed, 1103515245) + 12345) >>> 0;
      const j = seed % (i + 1);
      const t = a[i]!;
      a[i] = a[j]!;
      a[j] = t;
    }
    const bytes = encodeAssignments(a);
    expect(bytes.length).toBe(n * 2);
    expect(decodeAssignments(bytes)).toEqual(a);
    expect(isPermutation(a)).toBe(true);
  });

  it('is little-endian', () => {
    expect([...encodeAssignments(new Uint32Array([0x0102]))]).toEqual([0x02, 0x01]);
  });

  it('isPermutation rejects a repeated or out-of-range value', () => {
    expect(isPermutation(new Uint32Array([0, 1, 1]))).toBe(false);
    expect(isPermutation(new Uint32Array([0, 1, 3]))).toBe(false);
    expect(isPermutation(new Uint32Array([2, 0, 1]))).toBe(true);
  });
});
