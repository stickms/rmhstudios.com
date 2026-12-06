/**
 * Image handling for MJify: decode, crop, resample, preview blend and the small string/byte helpers around
 * presets. The pure functions run in Node (tests); the decode functions need a browser.
 */
import {
  MAX_SOURCE_SIDE,
  NAME_MAX_CHARS,
  FILE_PREFIX_FORWARD,
  FILE_PREFIX_REVERSE,
  OVERLAP_BLEND,
  OVERLAP_BLUR_SIGMA,
} from './constants';
import type { CropScale, RgbImage } from './types';

const f32 = Math.fround;

// ── Decoding (browser) ─────────────────────────────────────────────────────────────────────────────────────────

const UNREADABLE = 'unreadable image';

type Context2d = CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D;

function makeContext(width: number, height: number): Context2d {
  // `willReadFrequently` keeps the backing store on the CPU: the only thing done with it is one getImageData.
  let ctx: Context2d | null;
  if (typeof OffscreenCanvas === 'function') {
    ctx = new OffscreenCanvas(width, height).getContext('2d', { willReadFrequently: true });
  } else {
    const canvas = document.createElement('canvas');
    canvas.width = width;
    canvas.height = height;
    ctx = canvas.getContext('2d', { willReadFrequently: true });
  }
  if (!ctx) throw new Error(UNREADABLE);
  return ctx;
}

function readPixels(source: CanvasImageSource, width: number, height: number): RgbImage {
  if (!(width > 0) || !(height > 0)) throw new Error(UNREADABLE);
  const ctx = makeContext(width, height);
  ctx.drawImage(source, 0, 0);
  const rgba = ctx.getImageData(0, 0, width, height).data;
  const count = width * height;
  const data = new Uint8Array(count * 3);
  for (let i = 0, s = 0, d = 0; i < count; i++, s += 4, d += 3) {
    data[d] = rgba[s]!;
    data[d + 1] = rgba[s + 1]!;
    data[d + 2] = rgba[s + 2]!;
  }
  return { width, height, data };
}

/** Decode a picked file; scaled down (never up) so neither side exceeds MAX_SOURCE_SIDE. Alpha is dropped as stored. */
export async function decodeImage(blob: Blob): Promise<RgbImage> {
  try {
    let bitmap = await createImageBitmap(blob);
    try {
      const { width, height } = bitmap;
      if (width > MAX_SOURCE_SIDE || height > MAX_SOURCE_SIDE) {
        const scale = Math.min(MAX_SOURCE_SIDE / width, MAX_SOURCE_SIDE / height);
        const resizeWidth = Math.max(1, Math.round(width * scale));
        const resizeHeight = Math.max(1, Math.round(height * scale));
        bitmap.close();
        bitmap = await createImageBitmap(blob, { resizeWidth, resizeHeight, resizeQuality: 'high' });
      }
      return readPixels(bitmap, bitmap.width, bitmap.height);
    } finally {
      bitmap.close();
    }
  } catch {
    throw new Error(UNREADABLE);
  }
}

/** A bundled asset, through an Image element: a small asset is inlined as a data: URL, which fetch cannot read. */
export async function loadImageUrl(url: string): Promise<RgbImage> {
  try {
    const img = new Image();
    img.src = url;
    await img.decode();
    return readPixels(img, img.naturalWidth, img.naturalHeight);
  } catch {
    throw new Error(UNREADABLE);
  }
}

// ── Crop and resample (pure) ───────────────────────────────────────────────────────────────────────────────────

/** obamify's CropScale::apply geometry; every intermediate rounded to f32 as the reference computes it. */
export function cropRect(width: number, height: number, crop: CropScale): { x0: number; y0: number; size: number } {
  const scale = f32(crop.scale);
  const s = Number.isNaN(scale) || scale < 1 ? 1 : scale;
  const baseSide = f32(Math.min(width, height));
  const cropSide = Math.min(Math.max(Math.floor(f32(baseSide / s)), 1), width, height);
  const maxXOff = Math.max(f32(width - cropSide), 0);
  const maxYOff = Math.max(f32(height - cropSide), 0);
  // In the reference a NaN offset survives the clamp and `NaN as u32` is 0: the crop starts at the edge.
  const cx = Number.isNaN(crop.x) ? -1 : f32(crop.x);
  const cy = Number.isNaN(crop.y) ? -1 : f32(crop.y);
  const xn = f32(f32(Math.min(Math.max(cx, -1), 1) + 1) * 0.5);
  const yn = f32(f32(Math.min(Math.max(cy, -1), 1) + 1) * 0.5);
  return { x0: Math.floor(f32(xn * maxXOff)), y0: Math.floor(f32(yn * maxYOff)), size: cropSide };
}

const LANCZOS_A = 3;

function lanczos3(x: number): number {
  if (x === 0) return 1;
  if (x <= -LANCZOS_A || x >= LANCZOS_A) return 0;
  const px = Math.PI * x;
  return (LANCZOS_A * Math.sin(px) * Math.sin(px / LANCZOS_A)) / (px * px);
}

interface AxisWeights {
  taps: number;
  /** Source index (already clamped into 0..size-1) of every tap, `taps` per output sample. */
  index: Int32Array;
  /** Normalized weight of every tap. */
  weight: Float32Array;
}

/** The weights of one axis, computed once and shared by every row (or column) of the pass. */
function axisWeights(size: number, side: number): AxisWeights {
  const ratio = size / side;
  const kernelScale = Math.max(1, ratio);
  const support = LANCZOS_A * kernelScale;
  const taps = Math.ceil(support * 2) + 1;
  const index = new Int32Array(side * taps);
  const weight = new Float32Array(side * taps);
  for (let i = 0; i < side; i++) {
    const center = (i + 0.5) * ratio;
    const first = Math.floor(center - support);
    const base = i * taps;
    let sum = 0;
    for (let t = 0; t < taps; t++) {
      const j = first + t;
      const w = lanczos3((j + 0.5 - center) / kernelScale);
      index[base + t] = j < 0 ? 0 : j > size - 1 ? size - 1 : j;
      weight[base + t] = w;
      sum += w;
    }
    if (sum !== 0) for (let t = 0; t < taps; t++) weight[base + t] = weight[base + t]! / sum;
  }
  return { taps, index, weight };
}

/** The square (x0, y0, size) of `image` resampled to side x side: separable Lanczos-3, edges clamped to the square. */
export function resampleLanczos3(image: RgbImage, x0: number, y0: number, size: number, side: number): Uint8Array {
  const { width, data } = image;
  const w = axisWeights(size, side);
  const { taps, index, weight } = w;

  // Horizontal pass: size rows of the square into `side` columns, kept in float.
  const mid = new Float32Array(size * side * 3);
  for (let y = 0; y < size; y++) {
    const rowBase = (y0 + y) * width + x0;
    let o = y * side * 3;
    for (let x = 0; x < side; x++) {
      let r = 0;
      let g = 0;
      let b = 0;
      const base = x * taps;
      for (let t = 0; t < taps; t++) {
        const k = weight[base + t]!;
        const p = (rowBase + index[base + t]!) * 3;
        r += data[p]! * k;
        g += data[p + 1]! * k;
        b += data[p + 2]! * k;
      }
      mid[o++] = r;
      mid[o++] = g;
      mid[o++] = b;
    }
  }

  // Vertical pass, rounded and clamped to bytes.
  const out = new Uint8Array(side * side * 3);
  const stride = side * 3;
  for (let y = 0; y < side; y++) {
    const base = y * taps;
    let o = y * stride;
    for (let x = 0; x < stride; x++) {
      let acc = 0;
      for (let t = 0; t < taps; t++) acc += mid[index[base + t]! * stride + x]! * weight[base + t]!;
      out[o++] = acc <= 0 ? 0 : acc >= 255 ? 255 : Math.round(acc);
    }
  }
  return out;
}

/** Crop the square `crop` selects and resample it to side x side (a plain copy when it is already that size). */
export function applyCrop(image: RgbImage, crop: CropScale, side: number): Uint8Array {
  const { x0, y0, size } = cropRect(image.width, image.height, crop);
  if (size === side) {
    const out = new Uint8Array(side * side * 3);
    for (let y = 0; y < side; y++) {
      const from = ((y0 + y) * image.width + x0) * 3;
      out.set(image.data.subarray(from, from + side * 3), y * side * 3);
    }
    return out;
  }
  return resampleLanczos3(image, x0, y0, size, side);
}

// ── Overlap preview (pure) ─────────────────────────────────────────────────────────────────────────────────────

const BLUR_RADIUS = 5;

const BLUR_KERNEL = (() => {
  const kernel = new Float32Array(BLUR_RADIUS * 2 + 1);
  let sum = 0;
  for (let i = -BLUR_RADIUS; i <= BLUR_RADIUS; i++) {
    const v = Math.exp(-(i * i) / (2 * OVERLAP_BLUR_SIGMA * OVERLAP_BLUR_SIGMA));
    kernel[i + BLUR_RADIUS] = v;
    sum += v;
  }
  for (let i = 0; i < kernel.length; i++) kernel[i] = kernel[i]! / sum;
  return kernel;
})();

/** Separable gaussian blur of an RGB image, edges clamped, rounded to bytes. */
function blur(src: Uint8Array, side: number, tmp: Float32Array): Uint8Array {
  const stride = side * 3;
  const last = side - 1;
  for (let y = 0; y < side; y++) {
    for (let x = 0; x < side; x++) {
      for (let c = 0; c < 3; c++) {
        let acc = 0;
        for (let k = -BLUR_RADIUS; k <= BLUR_RADIUS; k++) {
          const xx = x + k < 0 ? 0 : x + k > last ? last : x + k;
          acc += src[y * stride + xx * 3 + c]! * BLUR_KERNEL[k + BLUR_RADIUS]!;
        }
        tmp[y * stride + x * 3 + c] = acc;
      }
    }
  }
  const out = new Uint8Array(side * stride);
  for (let y = 0; y < side; y++) {
    for (let x = 0; x < stride; x++) {
      let acc = 0;
      for (let k = -BLUR_RADIUS; k <= BLUR_RADIUS; k++) {
        const yy = y + k < 0 ? 0 : y + k > last ? last : y + k;
        acc += tmp[yy * stride + x]! * BLUR_KERNEL[k + BLUR_RADIUS]!;
      }
      out[y * stride + x] = Math.round(acc);
    }
  }
  return out;
}

/** obamify's blend_rgb_images: the mean of the blurs plus OVERLAP_BLEND of both images' high-pass layers. */
export function overlapPreview(a: Uint8Array, b: Uint8Array, side: number): Uint8Array {
  const tmp = new Float32Array(side * side * 3);
  const ga = blur(a, side, tmp);
  const gb = blur(b, side, tmp);
  const out = new Uint8Array(a.length);
  const k = OVERLAP_BLEND;
  for (let i = 0; i < out.length; i++) {
    const low = 0.5 * (ga[i]! + gb[i]!);
    const v = low + k * (a[i]! - ga[i]! + (b[i]! - gb[i]!));
    out[i] = Math.round(v < 0 ? 0 : v > 255 ? 255 : v);
  }
  return out;
}

export function rgbToRgba(rgb: Uint8Array): Uint8Array {
  const count = rgb.length / 3;
  const out = new Uint8Array(count * 4);
  for (let i = 0, s = 0, d = 0; i < count; i++, s += 3, d += 4) {
    out[d] = rgb[s]!;
    out[d + 1] = rgb[s + 1]!;
    out[d + 2] = rgb[s + 2]!;
    out[d + 3] = 255;
  }
  return out;
}

// ── Names and numbers (pure) ───────────────────────────────────────────────────────────────────────────────────

export function defaultPresetName(fileName: string): string {
  const dot = fileName.lastIndexOf('.');
  const stem = dot > 0 ? fileName.slice(0, dot) : fileName;
  const name = stem === '' ? 'untitled' : stem;
  const chars = Array.from(name);
  return chars.length > NAME_MAX_CHARS ? chars.slice(0, NAME_MAX_CHARS).join('') : name;
}

const U32_MAX = 4294967295;

export function nextVersionName(name: string): string {
  const at = name.lastIndexOf(' v');
  if (at >= 0) {
    const tail = name.slice(at + 2);
    if (/^\+?\d+$/.test(tail)) {
      const version = Number(tail);
      if (version < U32_MAX) return `${name.slice(0, at)} v${version + 1}`;
    }
  }
  return `${name} v2`;
}

export function gifFileName(name: string, reverse: boolean): string {
  const prefix = reverse ? FILE_PREFIX_REVERSE : FILE_PREFIX_FORWARD;
  return `${prefix}${name.replace(/[^A-Za-z0-9 _.-]/gu, '_')}.gif`;
}

export function scaleProximity(proximity: number, side: number): number {
  return Math.trunc(proximity / (side / 128));
}

// ── Assignments (pure) ─────────────────────────────────────────────────────────────────────────────────────────

/** Little-endian u16: 256 x 256 cells is the largest grid, so every index fits. */
export function encodeAssignments(a: Uint32Array): Uint8Array {
  const out = new Uint8Array(a.length * 2);
  for (let i = 0, o = 0; i < a.length; i++) {
    const v = a[i]!;
    out[o++] = v & 255;
    out[o++] = (v >>> 8) & 255;
  }
  return out;
}

export function decodeAssignments(bytes: Uint8Array): Uint32Array {
  const out = new Uint32Array(bytes.length >> 1);
  for (let i = 0; i < out.length; i++) out[i] = bytes[i * 2]! | (bytes[i * 2 + 1]! << 8);
  return out;
}

export function isPermutation(a: Uint32Array): boolean {
  const seen = new Uint8Array(a.length);
  for (let i = 0; i < a.length; i++) {
    const v = a[i]!;
    if (v >= a.length || seen[v] === 1) return false;
    seen[v] = 1;
  }
  return true;
}
