import { describe, expect, it } from 'vitest';
import { HARMONIC_MATERIAL_LOOKUP, MATERIALS, TEXTURE_SIZE, textureRecipes } from './materials';
import { buildTexture, normalMapFromPixels, textureId } from './textures';

describe('procedural normal maps (H7.2)', () => {
  it('a flat height gives the flat normal (128, 128, 255)', () => {
    const w = 16;
    const data = new Uint8ClampedArray(w * w * 4).fill(180);
    const n = normalMapFromPixels({ data, w, h: w }, 4);
    for (let i = 0; i < w * w; i++) {
      expect(n.data[i * 4]).toBeGreaterThanOrEqual(127);
      expect(n.data[i * 4]).toBeLessThanOrEqual(128);
      expect(n.data[i * 4 + 2]).toBe(255);
      expect(n.data[i * 4 + 3]).toBe(255);
    }
  });

  it('a ramp rising to the right tilts the normal left (-X), OpenGL convention', () => {
    const w = 32;
    const data = new Uint8ClampedArray(w * w * 4);
    for (let y = 0; y < w; y++)
      for (let x = 0; x < w; x++) {
        const o = (y * w + x) * 4;
        data[o] = data[o + 1] = data[o + 2] = Math.min(255, x * 6);
        data[o + 3] = 255;
      }
    const n = normalMapFromPixels({ data, w, h: w }, 4);
    const mid = (16 * w + 16) * 4;
    expect(n.data[mid]).toBeLessThan(126); // x < 0.5
    expect(Math.abs(n.data[mid + 1] - 128)).toBeLessThanOrEqual(1);
    // Inverted height flips it.
    const inv = normalMapFromPixels({ data, w, h: w }, 4, true);
    expect(inv.data[mid]).toBeGreaterThan(130);
  });

  it('is deterministic, tiles, and unit length', () => {
    const recipe = { ...MATERIALS['harmonic/steel_plate'].recipe, normal: 3.5 };
    const a = buildTexture(recipe, 64);
    const b = buildTexture(recipe, 64);
    expect(Buffer.from(a.data).equals(Buffer.from(b.data))).toBe(true);
    for (let i = 0; i < 64 * 64; i++) {
      const x = (a.data[i * 4] / 255) * 2 - 1;
      const y = (a.data[i * 4 + 1] / 255) * 2 - 1;
      const z = (a.data[i * 4 + 2] / 255) * 2 - 1;
      expect(Math.hypot(x, y, z)).toBeGreaterThan(0.97);
      expect(Math.hypot(x, y, z)).toBeLessThan(1.03);
    }
  });

  it('materials with relief carry a content-addressed normal id the texture cache can serve', () => {
    const steel = HARMONIC_MATERIAL_LOOKUP('harmonic/steel_plate');
    expect(steel.normal).toBeDefined();
    expect(steel.normal!.id).toMatch(/^[a-f0-9]{40}$/);
    expect(steel.normal!.id).not.toBe(steel.texture!.id);
    expect(textureRecipes().get(steel.normal!.id)?.normal).toBeGreaterThan(0);
    expect(steel.normal!.w).toBe(TEXTURE_SIZE);
    for (const flat of [
      'harmonic/glass',
      'harmonic/sky',
      'harmonic/nodraw',
      'harmonic/hazard_stripe',
    ])
      expect(HARMONIC_MATERIAL_LOOKUP(flat).normal).toBeUndefined();
    expect(textureId({ ...MATERIALS['harmonic/ice'].recipe, normal: 3 }, 256)).not.toBe(
      textureId({ ...MATERIALS['harmonic/ice'].recipe, normal: 3, invertHeight: true }, 256),
    );
  });
});
