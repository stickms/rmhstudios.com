import { describe, expect, it, vi } from 'vitest';
import sharp from 'sharp';
import { HARMONIC_MATERIAL_LOOKUP } from '../materials';
import { loadPhotoIndex, photoMaterials } from '../../client/photo';
import {
  buildIndex,
  buildMaterial,
  applySeams,
  colourGrade,
  flipNormalGreen,
  maskOf,
  roll,
  scaleNormal,
  sha1Hex,
  sha256Hex,
  verifySha256,
  type Raster,
  type SetImages,
} from './convert.server';
import {
  photoIndexSchema,
  sourcesSchema,
  setsNeeded,
  UNITS_PER_METRE,
  type MaterialSource,
} from './schema';
import sourcesJson from './sources.json';

const N = 16;

/** A tiny RGB image with a horizontal ramp so rolls and blends are visible. */
async function png(fn: (x: number, y: number) => [number, number, number]): Promise<Buffer> {
  const data = Buffer.alloc(N * N * 3);
  for (let y = 0; y < N; y++) for (let x = 0; x < N; x++) data.set(fn(x, y), (y * N + x) * 3);
  return sharp(data, { raw: { width: N, height: N, channels: 3 } })
    .png()
    .toBuffer();
}

async function synthetic(
  over: Partial<{ r: number; g: number; b: number; nor: [number, number, number] }> = {},
): Promise<SetImages> {
  return {
    diffuse: await png(() => [over.r ?? 200, over.g ?? 180, over.b ?? 160]),
    normal: await png(() => over.nor ?? [128, 200, 255]),
    normalConvention: 'gl',
    rough: await png(() => [100, 100, 100]),
    ao: await png((x) => [x < N / 2 ? 255 : 128, 0, 0]),
  };
}

const recipe = { sizeMetres: 2, aoStrength: 1 } as const;
const src: MaterialSource = { set: 'a', recipe };
const opts = { size: N, roughSize: N / 2 };

describe('hashing', () => {
  it('sha256 / sha1 hex of known bytes', () => {
    expect(sha256Hex(Buffer.from('abc'))).toBe(
      'ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad',
    );
    expect(sha1Hex(Buffer.from('abc'))).toBe('a9993e364706816aba3e25717850c26c9cd0d89d');
  });
  it('verifySha256 fails loudly on a mismatch', () => {
    const b = Buffer.from('abc');
    expect(() => verifySha256('x', b, sha256Hex(b))).not.toThrow();
    expect(() => verifySha256('x', b, '0'.repeat(64))).toThrow(/SHA-256 mismatch/);
  });
});

describe('maps', () => {
  it('flips the green channel of a DirectX normal map', () => {
    const r: Raster = { w: 1, h: 1, ch: 3, data: Uint8Array.from([10, 20, 250]) };
    expect([...flipNormalGreen(r).data]).toEqual([10, 235, 250]);
  });
  it('rolls with wrap-around', () => {
    const r: Raster = { w: 4, h: 1, ch: 1, data: Uint8Array.from([1, 2, 3, 4]) };
    expect([...roll(r, 0.25, 0).data]).toEqual([2, 3, 4, 1]);
  });
  it('scales normal strength and keeps unit length', () => {
    const r: Raster = { w: 1, h: 1, ch: 3, data: Uint8Array.from([255, 128, 200]) };
    const flat = scaleNormal(r, 0);
    expect(flat.data[0]).toBeGreaterThanOrEqual(127);
    expect(flat.data[0]).toBeLessThanOrEqual(129);
  });
  it('grades: AO multiplies, tint scales channels', () => {
    const d: Raster = { w: 2, h: 1, ch: 3, data: Uint8Array.from([200, 200, 200, 200, 200, 200]) };
    const ao: Raster = { w: 2, h: 1, ch: 1, data: Uint8Array.from([255, 128]) };
    const out = colourGrade(d, ao, { aoStrength: 1, tint: [1, 1, 0.5] });
    expect(out.data[0]).toBe(200);
    expect(out.data[2]).toBe(100);
    expect(out.data[3]).toBeLessThan(out.data[0]);
  });
  it('rust mask is high where red exceeds blue', () => {
    const d: Raster = { w: 2, h: 1, ch: 3, data: Uint8Array.from([220, 120, 40, 200, 200, 200]) };
    const m = maskOf({ from: 'rust', low: 0.1, high: 0.4 }, d, null);
    expect(m[0]).toBe(1);
    expect(m[1]).toBe(0);
  });
});

describe('seams (H7.1b)', () => {
  const flat = (v: number): Raster => ({
    w: 32,
    h: 32,
    ch: 3,
    data: new Uint8Array(32 * 32 * 3).fill(v),
  });
  it('darkens the albedo on the grid lines, tilts the normal there, leaves panel centres alone', () => {
    const nrm = {
      ...flat(0),
      data: Uint8Array.from({ length: 32 * 32 * 3 }, (_, i) => (i % 3 === 2 ? 255 : 128)),
    };
    const out = applySeams(flat(200), nrm, { panels: 2, widthPx: 3, depth: 0.5, bevel: 1 });
    const px = (r: Raster, x: number, y: number): number => r.data[(y * 32 + x) * 3];
    expect(px(out.diffuse, 16, 8)).toBeLessThan(120); // on the seam at x = 16
    expect(px(out.diffuse, 0, 8)).toBeLessThan(120); // wraps: the tile edge is a seam too
    expect(px(out.diffuse, 8, 8)).toBe(200); // panel centre untouched
    expect(Math.abs(px(out.normal, 15, 8) - 128)).toBeGreaterThan(10); // tilted beside the seam
    expect(px(out.normal, 8, 8)).toBe(128);
  });
  it('is part of the recipe and changes the built texture', async () => {
    const a = await synthetic();
    const plain = await buildMaterial('m', src, { a }, opts);
    const seamed = await buildMaterial(
      'm',
      { set: 'a', recipe: { ...recipe, seams: { panels: 2, widthPx: 2, depth: 0.5, bevel: 0.5 } } },
      { a },
      opts,
    );
    expect(seamed.texture.id).not.toBe(plain.texture.id);
    expect(seamed.normal.id).not.toBe(plain.normal.id);
  });
});

describe('buildMaterial', () => {
  it('builds three content-addressed WebP textures and a MaterialInfo-shaped entry', async () => {
    const b = await buildMaterial('harmonic/test', src, { a: await synthetic() }, opts);
    for (const t of [b.texture, b.normal, b.rough]) {
      expect(t.id).toMatch(/^[a-f0-9]{40}$/);
      expect(t.file).toBe(`tex/${t.id}.webp`);
      expect(sha1Hex(t.bytes)).toBe(t.id);
      expect((await sharp(t.bytes).metadata()).format).toBe('webp');
    }
    expect(b.texture.w).toBe(N);
    expect(b.rough.w).toBe(N / 2);
    expect(b.entry.unitsPerRepeat).toBeCloseTo(2 * UNITS_PER_METRE, 1);
    expect(b.entry.source).toBe('a');
    expect(b.entry.color.every((c) => c >= 0 && c <= 1)).toBe(true);
    expect(photoIndexSchema.safeParse(buildIndex([b])).success).toBe(true);
  });

  it('is deterministic (same inputs, same ids)', async () => {
    const sets = { a: await synthetic() };
    const a = await buildMaterial('m', src, sets, opts);
    const b = await buildMaterial('m', src, sets, opts);
    expect([a.texture.id, a.normal.id, a.rough.id]).toEqual([
      b.texture.id,
      b.normal.id,
      b.rough.id,
    ]);
  });

  it('a DirectX set yields the same normal as the flipped OpenGL one', async () => {
    const gl = await synthetic({ nor: [128, 60, 240] });
    const dx = {
      ...gl,
      normal: await png(() => [128, 255 - 60, 240]),
      normalConvention: 'dx' as const,
    };
    const a = await buildMaterial('m', src, { a: gl }, opts);
    const b = await buildMaterial('m', src, { a: dx }, opts);
    expect(b.normal.id).toBe(a.normal.id);
  });

  it('composite blends the under set where the mask is high', async () => {
    const top = await synthetic({ r: 220, g: 220, b: 220 });
    const under = await synthetic({ r: 60, g: 30, b: 10 });
    const rusty = { ...(await synthetic({ r: 220, g: 100, b: 20 })) };
    const comp: MaterialSource = {
      set: 'top',
      recipe: {
        sizeMetres: 1,
        aoStrength: 0,
        composite: { under: 'under', mask: { set: 'mask', from: 'rust', low: 0.1, high: 0.4 } },
      },
    };
    expect(setsNeeded(comp).sort()).toEqual(['mask', 'top', 'under']);
    const b = await buildMaterial('c', comp, { top, under, mask: rusty }, opts);
    const plain = await buildMaterial(
      'c',
      { set: 'top', recipe: { sizeMetres: 1, aoStrength: 0 } },
      { top },
      opts,
    );
    expect(b.texture.id).not.toBe(plain.texture.id);
    expect(b.entry.source).toBe('top+under');
    // Fully masked: the average colour is the under set's (dark brown), not the top's (light grey).
    expect(b.entry.color[0]).toBeLessThan(plain.entry.color[0] - 0.2);
  });
});

describe('sources.json', () => {
  it('parses, is CC0 only, pinned, and every material resolves its sets', () => {
    const s = sourcesSchema.parse(sourcesJson);
    for (const set of Object.values(s.sets)) {
      expect(set.license).toBe('CC0-1.0');
      expect(set.diffuse.sha256).not.toBe('0'.repeat(64));
      expect(set.normal.sha256).not.toBe('0'.repeat(64));
    }
    for (const m of Object.values(s.materials))
      for (const k of setsNeeded(m)) expect(s.sets[k]).toBeDefined();
    // Every textured procedural material has a photographic counterpart (glass stays procedural).
    for (const name of [
      'concrete',
      'steel_plate',
      'steel_rust',
      'paint_white_1971',
      'paint_white_2030',
      'ice',
      'snow',
      'grating',
      'wood_deck',
      'hazard_stripe',
      'enamel_green_1971',
      'enamel_green_2030',
      'linoleum_1971',
      'linoleum_2030',
    ])
      expect(s.materials[`harmonic/${name}`]).toBeDefined();
  });
});

describe('client photo loader', () => {
  const index = photoIndexSchema.parse({
    v: 1,
    materials: {
      'harmonic/steel_plate': {
        texture: { id: 'a'.repeat(40), w: 1024, h: 1024, alpha: false },
        normal: { id: 'b'.repeat(40), w: 1024, h: 1024 },
        rough: { id: 'c'.repeat(40), w: 512, h: 512 },
        color: [0.4, 0.4, 0.4],
        unitsPerRepeat: 78.74,
        source: 'polyhaven:x',
      },
    },
  });

  it('without an index (404, error, malformed) it is exactly the procedural lookup', async () => {
    expect(await loadPhotoIndex(async () => null)).toBeNull();
    expect(await loadPhotoIndex(async () => Promise.reject(new Error('offline')))).toBeNull();
    expect(await loadPhotoIndex(async () => ({ v: 2 }))).toBeNull();
    const m = photoMaterials(null);
    expect(m.lookup).toBe(HARMONIC_MATERIAL_LOOKUP);
    expect(m.textureUrls).toEqual({});
  });

  it('with an index it overlays photo entries and keeps the rest procedural', async () => {
    const fetchIndex = vi.fn(async () => index);
    const loaded = await loadPhotoIndex(fetchIndex);
    expect(loaded).not.toBeNull();
    const m = photoMaterials(loaded);
    const steel = m.lookup('harmonic/steel_plate');
    expect(steel.texture?.id).toBe('a'.repeat(40));
    expect(steel.normal?.id).toBe('b'.repeat(40));
    expect(steel.rough?.id).toBe('c'.repeat(40));
    expect(steel.unitsPerRepeat).toBe(78.74);
    expect(steel.surfaceProp).toBe('metal');
    expect(steel.source).toBe('polyhaven:x');
    // Not listed → untouched procedural; nodraw/sky never overlaid.
    expect(m.lookup('harmonic/ice')).toBe(HARMONIC_MATERIAL_LOOKUP('harmonic/ice'));
    expect(m.lookup('harmonic/nodraw').nodraw).toBe(true);
    expect(m.textureUrls[`tex/${'a'.repeat(40)}.webp`]).toBe(
      `/api/harmonic-game/assets/tex/${'a'.repeat(40)}.webp`,
    );
  });
});
