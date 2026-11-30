/**
 * NODE ONLY — the converter behind scripts/harmonic/build-assets.ts (H7.1): decoded CC0 source
 * maps + a recipe → the Harmonic channel's files (`tex/<sha1>.webp`) and its `photo/index.json`
 * entry. Pure over buffers (no network, no disk), so it is tested on tiny synthetic images.
 *
 * Pipeline per material: load the set's albedo / normal / roughness / AO at the output size →
 * (roll by `offset`, crop) → optional composite of an `under` set through a mask → albedo recipe
 * (saturation, tint, contrast, brightness, AO multiply) → normal (OpenGL convention: a DirectX
 * map's green is flipped; strength) → encode WebP → content-address by SHA-1.
 */
import { createHash } from 'node:crypto';
import sharp from 'sharp';
import { averageColor } from '../materials';
import {
  UNITS_PER_METRE,
  type MaterialSource,
  type PhotoEntry,
  type PhotoIndex,
  type PhotoRecipe,
} from './schema';

/** Output edge lengths (px): base and normal 1024, roughness 512 (H7.1). */
export const BASE_SIZE = 1024;
export const ROUGH_SIZE = 512;
/** Base colour WebP quality. */
export const BASE_QUALITY = 85;
/** Normal maps: lossy WebP q90 (H7.1b; near-lossless was ~15 MB for the set, q90 shows no banding once lit). */
export const NORMAL_QUALITY = 90;
export const ROUGH_QUALITY = 80;
/** Roughness used when a set ships none. */
const DEFAULT_ROUGH = 0.7;

export const sha256Hex = (b: Buffer | Uint8Array): string =>
  createHash('sha256').update(b).digest('hex');
export const sha1Hex = (b: Buffer | Uint8Array): string =>
  createHash('sha1').update(b).digest('hex');

/** Throws unless the bytes hash to `expected` (the pin in sources.json). */
export function verifySha256(what: string, bytes: Buffer, expected: string): void {
  const got = sha256Hex(bytes);
  if (got !== expected) {
    throw new Error(`SHA-256 mismatch for ${what}: pinned ${expected}, downloaded ${got}`);
  }
}

/** Interleaved 8-bit raster. */
export interface Raster {
  w: number;
  h: number;
  ch: 1 | 3;
  data: Uint8Array;
}

/** Decoded maps of one set, as encoded image buffers (jpg/png/webp). */
export interface SetImages {
  diffuse: Buffer;
  normal: Buffer;
  normalConvention: 'gl' | 'dx';
  rough?: Buffer;
  ao?: Buffer;
}

export async function loadRgb(buf: Buffer, size: number): Promise<Raster> {
  const { data, info } = await sharp(buf)
    .removeAlpha()
    .toColourspace('srgb')
    .resize(size, size, { fit: 'fill', kernel: 'lanczos3' })
    .raw()
    .toBuffer({ resolveWithObject: true });
  return { w: info.width, h: info.height, ch: 3, data: new Uint8Array(data) };
}

export async function loadGray(buf: Buffer, size: number): Promise<Raster> {
  const { data, info } = await sharp(buf)
    .removeAlpha()
    .toColourspace('b-w')
    .resize(size, size, { fit: 'fill', kernel: 'lanczos3' })
    .raw()
    .toBuffer({ resolveWithObject: true });
  return { w: info.width, h: info.height, ch: 1, data: new Uint8Array(data) };
}

/** A DirectX (+Y down) tangent-space normal map as OpenGL (+Y up): invert the green channel. */
export function flipNormalGreen(r: Raster): Raster {
  const data = new Uint8Array(r.data);
  for (let i = 1; i < data.length; i += 3) data[i] = 255 - data[i];
  return { ...r, data };
}

/** Wrap-around shift by fractions of a tile; seams stay seamless. */
export function roll(r: Raster, u: number, v: number): Raster {
  const dx = Math.round(u * r.w) % r.w;
  const dy = Math.round(v * r.h) % r.h;
  if (!dx && !dy) return r;
  const out = new Uint8Array(r.data.length);
  for (let y = 0; y < r.h; y++) {
    const sy = (y + dy) % r.h;
    for (let x = 0; x < r.w; x++) {
      const sx = (x + dx) % r.w;
      for (let c = 0; c < r.ch; c++) {
        out[(y * r.w + x) * r.ch + c] = r.data[(sy * r.w + sx) * r.ch + c];
      }
    }
  }
  return { ...r, data: out };
}

/** Crop a square (fractions) and scale it back to the raster's size. */
export async function cropFraction(
  r: Raster,
  c: { x: number; y: number; size: number },
): Promise<Raster> {
  const side = Math.max(1, Math.round(c.size * r.w));
  const left = Math.min(r.w - side, Math.round(c.x * r.w));
  const top = Math.min(r.h - side, Math.round(c.y * r.h));
  const { data } = await sharp(Buffer.from(r.data), {
    raw: { width: r.w, height: r.h, channels: r.ch },
  })
    .extract({ left, top, width: side, height: side })
    .resize(r.w, r.h, { fit: 'fill', kernel: 'lanczos3' })
    .raw()
    .toBuffer({ resolveWithObject: true });
  return { ...r, data: new Uint8Array(data) };
}

const clamp01 = (x: number): number => (x < 0 ? 0 : x > 1 ? 1 : x);
const smoothstep = (lo: number, hi: number, x: number): number => {
  if (hi <= lo) return x >= hi ? 1 : 0;
  const t = clamp01((x - lo) / (hi - lo));
  return t * t * (3 - 2 * t);
};

/** Unit-length, strength-scaled normal map (OpenGL convention); input and output are RGB8. */
export function scaleNormal(r: Raster, strength: number): Raster {
  const out = new Uint8Array(r.data.length);
  for (let i = 0; i < r.data.length; i += 3) {
    const x = ((r.data[i] / 255) * 2 - 1) * strength;
    const y = ((r.data[i + 1] / 255) * 2 - 1) * strength;
    const z = (r.data[i + 2] / 255) * 2 - 1;
    const l = Math.hypot(x, y, z) || 1;
    out[i] = Math.round(((x / l) * 0.5 + 0.5) * 255);
    out[i + 1] = Math.round(((y / l) * 0.5 + 0.5) * 255);
    out[i + 2] = Math.round(((z / l) * 0.5 + 0.5) * 255);
  }
  return { ...r, data: out };
}

/** Mask 0..1 over a set's maps (see `maskSchema`). */
export function maskOf(
  m: { from: 'rust' | 'luma' | 'ao'; low: number; high: number; invert?: boolean },
  diffuse: Raster,
  ao: Raster | null,
): Float32Array {
  const n = diffuse.w * diffuse.h;
  const out = new Float32Array(n);
  if (m.from === 'ao' && !ao) throw new Error('mask from "ao" needs a set with an AO map');
  for (let p = 0; p < n; p++) {
    let v: number;
    if (m.from === 'rust') v = (diffuse.data[p * 3] - diffuse.data[p * 3 + 2]) / 255;
    else if (m.from === 'luma') {
      v =
        (0.2126 * diffuse.data[p * 3] +
          0.7152 * diffuse.data[p * 3 + 1] +
          0.0722 * diffuse.data[p * 3 + 2]) /
        255;
    } else v = ao!.data[p] / 255;
    let s = smoothstep(m.low, m.high, v);
    if (m.invert) s = 1 - s;
    out[p] = s;
  }
  return out;
}

interface Layer {
  diffuse: Raster;
  normal: Raster;
  rough: Raster;
  ao: Raster | null;
}

async function loadLayer(
  images: SetImages,
  size: number,
  roughSize: number,
  r: PhotoRecipe,
): Promise<Layer> {
  let normal = await loadRgb(images.normal, size);
  if (images.normalConvention === 'dx') normal = flipNormalGreen(normal);
  let layer: Layer = {
    diffuse: await loadRgb(images.diffuse, size),
    normal,
    rough: images.rough
      ? await loadGray(images.rough, roughSize)
      : constGray(roughSize, DEFAULT_ROUGH),
    ao: images.ao ? await loadGray(images.ao, size) : null,
  };
  if (r.crop) {
    const c = r.crop;
    layer = {
      diffuse: await cropFraction(layer.diffuse, c),
      normal: await cropFraction(layer.normal, c),
      rough: await cropFraction(layer.rough, c),
      ao: layer.ao ? await cropFraction(layer.ao, c) : null,
    };
  }
  if (r.offset) {
    const [u, v] = r.offset;
    layer = {
      diffuse: roll(layer.diffuse, u, v),
      normal: roll(layer.normal, u, v),
      rough: roll(layer.rough, u, v),
      ao: layer.ao ? roll(layer.ao, u, v) : null,
    };
  }
  return layer;
}

function constGray(size: number, v: number): Raster {
  return { w: size, h: size, ch: 1, data: new Uint8Array(size * size).fill(Math.round(v * 255)) };
}

/** Resize a raster to `size` (for the half-size roughness mask-blend). */
async function resized(r: Raster, size: number): Promise<Raster> {
  if (r.w === size) return r;
  const { data } = await sharp(Buffer.from(r.data), {
    raw: { width: r.w, height: r.h, channels: r.ch },
  })
    .resize(size, size, { fit: 'fill', kernel: 'lanczos3' })
    .raw()
    .toBuffer({ resolveWithObject: true });
  return { w: size, h: size, ch: r.ch, data: new Uint8Array(data) };
}

/** Saturation, tint, contrast, brightness and AO on gamma-encoded RGB8, in that order. */
export function colourGrade(
  diffuse: Raster,
  ao: Raster | null,
  r: Pick<PhotoRecipe, 'tint' | 'saturation' | 'brightness' | 'contrast' | 'aoStrength'>,
  tintOverride?: [number, number, number],
): Raster {
  const tint = tintOverride ?? r.tint ?? [1, 1, 1];
  const sat = r.saturation ?? 1;
  const bri = r.brightness ?? 1;
  const con = r.contrast ?? 1;
  const aoS = r.aoStrength ?? 0.7;
  const out = new Uint8Array(diffuse.data.length);
  for (let p = 0; p < diffuse.w * diffuse.h; p++) {
    let R = diffuse.data[p * 3] / 255;
    let G = diffuse.data[p * 3 + 1] / 255;
    let B = diffuse.data[p * 3 + 2] / 255;
    const l = 0.2126 * R + 0.7152 * G + 0.0722 * B;
    R = l + (R - l) * sat;
    G = l + (G - l) * sat;
    B = l + (B - l) * sat;
    R *= tint[0];
    G *= tint[1];
    B *= tint[2];
    R = (R - 0.5) * con + 0.5;
    G = (G - 0.5) * con + 0.5;
    B = (B - 0.5) * con + 0.5;
    let k = bri;
    if (ao && aoS > 0) k *= 1 - aoS * (1 - ao.data[p] / 255);
    out[p * 3] = Math.round(clamp01(R * k) * 255);
    out[p * 3 + 1] = Math.round(clamp01(G * k) * 255);
    out[p * 3 + 2] = Math.round(clamp01(B * k) * 255);
  }
  return { ...diffuse, data: out };
}

function blendRaster(a: Raster, b: Raster, m: Float32Array): Raster {
  const out = new Uint8Array(a.data.length);
  for (let p = 0; p < m.length; p++) {
    for (let c = 0; c < a.ch; c++) {
      const i = p * a.ch + c;
      out[i] = Math.round(a.data[i] * (1 - m[p]) + b.data[i] * m[p]);
    }
  }
  return { ...a, data: out };
}

/**
 * Panel seams (H7.1b): V-grooves at every 1/`panels` of the tile (both axes, wrapping, so tiling is
 * kept) — darkens the albedo and tilts the normal across each groove. Returns new rasters.
 */
export function applySeams(
  diffuse: Raster,
  normal: Raster,
  s: NonNullable<PhotoRecipe['seams']>,
): { diffuse: Raster; normal: Raster } {
  const { w, h } = diffuse;
  const dOut = new Uint8Array(diffuse.data);
  const nOut = new Uint8Array(normal.data);
  const px = w / s.panels;
  const py = h / s.panels;
  /** Signed distance (px) to the nearest line of a periodic grid, and the groove profile there. */
  const groove = (v: number, period: number): { g: number; side: number } => {
    const k = Math.round(v / period);
    const d = v - k * period;
    const g = Math.max(0, 1 - Math.abs(d) / s.widthPx);
    return { g: g * g * (3 - 2 * g), side: d < 0 ? -1 : 1 };
  };
  for (let y = 0; y < h; y++) {
    const gy = groove(y, py);
    for (let x = 0; x < w; x++) {
      const gx = groove(x, px);
      const g = Math.max(gx.g, gy.g);
      if (g <= 0) continue;
      const i = (y * w + x) * 3;
      const k = 1 - s.depth * g;
      dOut[i] = Math.round(dOut[i] * k);
      dOut[i + 1] = Math.round(dOut[i + 1] * k);
      dOut[i + 2] = Math.round(dOut[i + 2] * k);
      const nx = (nOut[i] / 255) * 2 - 1 - gx.side * gx.g * s.bevel;
      const ny = (nOut[i + 1] / 255) * 2 - 1 + gy.side * gy.g * s.bevel;
      const nz = (nOut[i + 2] / 255) * 2 - 1;
      const l = Math.hypot(nx, ny, nz) || 1;
      nOut[i] = Math.round(((nx / l) * 0.5 + 0.5) * 255);
      nOut[i + 1] = Math.round(((ny / l) * 0.5 + 0.5) * 255);
      nOut[i + 2] = Math.round(((nz / l) * 0.5 + 0.5) * 255);
    }
  }
  return { diffuse: { ...diffuse, data: dOut }, normal: { ...normal, data: nOut } };
}

export interface BuiltTexture {
  /** 40-hex SHA-1 of `bytes`: the file is `tex/<id>.webp`. */
  id: string;
  file: string;
  bytes: Buffer;
  w: number;
  h: number;
}

async function encode(r: Raster, quality: number, nearLossless: boolean): Promise<BuiltTexture> {
  // Roughness is single-channel; WebP stores RGB, so expand it (the engine reads R).
  const rgb: Raster =
    r.ch === 3
      ? r
      : {
          ...r,
          ch: 3,
          data: Uint8Array.from({ length: r.data.length * 3 }, (_, i) => r.data[Math.floor(i / 3)]),
        };
  const bytes = await sharp(Buffer.from(rgb.data), {
    raw: { width: rgb.w, height: rgb.h, channels: 3 },
  })
    .webp({ quality, nearLossless, effort: 4, smartSubsample: false })
    .toBuffer();
  const id = sha1Hex(bytes);
  return { id, file: `tex/${id}.webp`, bytes, w: rgb.w, h: rgb.h };
}

export interface BuiltMaterial {
  name: string;
  texture: BuiltTexture;
  normal: BuiltTexture;
  rough: BuiltTexture;
  entry: PhotoEntry;
}

export interface BuildOptions {
  size?: number;
  roughSize?: number;
  /** Provider:id labels per set key, for the index's `source`. */
  labels?: Record<string, string>;
}

/** Builds one material's three textures and its index entry from the decoded sets it needs. */
export async function buildMaterial(
  name: string,
  src: MaterialSource,
  sets: Record<string, SetImages>,
  opts: BuildOptions = {},
): Promise<BuiltMaterial> {
  const size = opts.size ?? BASE_SIZE;
  const roughSize = opts.roughSize ?? ROUGH_SIZE;
  const r = src.recipe;
  const need = (k: string): SetImages => {
    const s = sets[k];
    if (!s) throw new Error(`${name}: set "${k}" was not provided`);
    return s;
  };
  const top = await loadLayer(need(src.set), size, roughSize, r);
  let diffuse = colourGrade(top.diffuse, top.ao, r);
  let normal = top.normal;
  let rough = top.rough;

  if (r.composite) {
    const c = r.composite;
    const under = await loadLayer(need(c.under), size, roughSize, r);
    const underDiffuse = colourGrade(under.diffuse, under.ao, r, c.underTint ?? [1, 1, 1]);
    const maskSet = await loadLayer(need(c.mask.set), size, roughSize, r);
    const m = maskOf(c.mask, maskSet.diffuse, maskSet.ao);
    diffuse = blendRaster(diffuse, underDiffuse, m);
    normal = scaleNormal(blendRaster(normal, under.normal, m), 1);
    const mHalf = new Float32Array(roughSize * roughSize);
    const stride = size / roughSize;
    for (let y = 0; y < roughSize; y++) {
      for (let x = 0; x < roughSize; x++) {
        mHalf[y * roughSize + x] = m[Math.floor(y * stride) * size + Math.floor(x * stride)];
      }
    }
    rough = blendRaster(rough, await resized(under.rough, roughSize), mHalf);
  }

  const strength = r.normalStrength ?? 1;
  if (strength !== 1) normal = scaleNormal(normal, strength);
  if (r.roughScale && r.roughScale !== 1) {
    rough = {
      ...rough,
      data: rough.data.map((v) => Math.round(clamp01((v / 255 - 0.5) * r.roughScale! + 0.5) * 255)),
    };
  }

  if (r.seams) {
    const seamed = applySeams(diffuse, normal, r.seams);
    diffuse = seamed.diffuse;
    normal = seamed.normal;
  }

  const [texture, normalTex, roughTex] = await Promise.all([
    encode(diffuse, BASE_QUALITY, false),
    encode(normal, NORMAL_QUALITY, false),
    encode(rough, ROUGH_QUALITY, false),
  ]);

  const rgba = new Uint8ClampedArray(diffuse.w * diffuse.h * 4);
  for (let p = 0; p < diffuse.w * diffuse.h; p++) {
    rgba[p * 4] = diffuse.data[p * 3];
    rgba[p * 4 + 1] = diffuse.data[p * 3 + 1];
    rgba[p * 4 + 2] = diffuse.data[p * 3 + 2];
    rgba[p * 4 + 3] = 255;
  }
  const label = (k: string): string => opts.labels?.[k] ?? k;
  const source = [src.set, ...(r.composite ? [r.composite.under] : [])].map(label).join('+');
  const entry: PhotoEntry = {
    texture: { id: texture.id, w: texture.w, h: texture.h, alpha: false },
    normal: { id: normalTex.id, w: normalTex.w, h: normalTex.h },
    rough: { id: roughTex.id, w: roughTex.w, h: roughTex.h },
    color: averageColor(rgba).map((v) => Math.round(v * 1000) / 1000) as [number, number, number],
    unitsPerRepeat: Math.round(r.sizeMetres * UNITS_PER_METRE * 100) / 100,
    ...(r.envmask !== undefined ? { envmask: r.envmask } : {}),
    source,
  };
  return { name, texture, normal: normalTex, rough: roughTex, entry };
}

export function buildIndex(built: BuiltMaterial[]): PhotoIndex {
  const materials: PhotoIndex['materials'] = {};
  for (const b of [...built].sort((a, c) => (a.name < c.name ? -1 : 1)))
    materials[b.name] = b.entry;
  return { v: 1, materials };
}
