/**
 * The part of a picture, video or GIF to keep, as fractions of its width and height (0 to 1), so one crop holds for
 * any size the file is read at. Pure: the crop editor (`components/toolbox/convert/ui/CropEditor.tsx`) moves it, the
 * canvas engine cuts pictures with {@link cropPixels}, and ffmpeg cuts video and GIFs with {@link cropFilter}.
 */
import { clamp } from '@/lib/core/math';

export interface Crop {
  x: number;
  y: number;
  w: number;
  h: number;
}

export const FULL_CROP: Crop = { x: 0, y: 0, w: 1, h: 1 };

/** The smallest side a crop may have, as a fraction: past this the box is too small to grab. */
export const MIN_CROP = 0.02;

/** Aspect presets the editor offers; `null` is free. Width over height. */
export const CROP_ASPECTS = [
  { id: 'free', ratio: null },
  { id: 'original', ratio: null },
  { id: '1:1', ratio: 1 },
  { id: '4:3', ratio: 4 / 3 },
  { id: '3:4', ratio: 3 / 4 },
  { id: '16:9', ratio: 16 / 9 },
  { id: '9:16', ratio: 9 / 16 },
] as const;

export type CropAspectId = (typeof CROP_ASPECTS)[number]['id'];

const round = (n: number) => Math.round(n * 10_000) / 10_000;

/** `crop` held inside the frame, no side under {@link MIN_CROP}, rounded to four places. */
export function clampCrop(crop: Crop): Crop {
  const w = clamp(crop.w, MIN_CROP, 1);
  const h = clamp(crop.h, MIN_CROP, 1);
  return { x: round(clamp(crop.x, 0, 1 - w)), y: round(clamp(crop.y, 0, 1 - h)), w: round(w), h: round(h) };
}

/** Whether `crop` keeps the whole frame, so the job adds no cut. */
export function isFullCrop(crop: Crop | null | undefined): boolean {
  return !crop || (crop.x <= 0.0005 && crop.y <= 0.0005 && crop.w >= 0.9995 && crop.h >= 0.9995);
}

/**
 * The largest box of `ratio` (width over height, in pixels) inside `crop`, centred on it, for a frame `aspect` wide
 * over high. The fractions are of the frame's own sides, so a square in pixels is not a square in fractions.
 */
export function fitAspect(crop: Crop, ratio: number, aspect: number): Crop {
  // In fractions, width / height = ratio / aspect.
  const k = ratio / aspect;
  let w = crop.w;
  let h = w / k;
  if (h > crop.h) {
    h = crop.h;
    w = h * k;
  }
  return clampCrop({ x: crop.x + (crop.w - w) / 2, y: crop.y + (crop.h - h) / 2, w, h });
}

export type CropHandle = 'move' | 'nw' | 'ne' | 'sw' | 'se';

/**
 * `start` with `handle` dragged by `dx`, `dy` (fractions of the frame). A corner keeps the opposite corner where it
 * was; with `ratio` (and the frame's `aspect`) the box keeps its shape, led by the larger of the two moves.
 */
export function dragCrop(start: Crop, handle: CropHandle, dx: number, dy: number, ratio: number | null = null, aspect = 1): Crop {
  if (handle === 'move') return clampCrop({ ...start, x: start.x + dx, y: start.y + dy });
  const west = handle === 'nw' || handle === 'sw';
  const north = handle === 'nw' || handle === 'ne';
  // The corner that stays put.
  const ax = west ? start.x + start.w : start.x;
  const ay = north ? start.y + start.h : start.y;
  let w = clamp(start.w + (west ? -dx : dx), MIN_CROP, west ? ax : 1 - ax);
  let h = clamp(start.h + (north ? -dy : dy), MIN_CROP, north ? ay : 1 - ay);
  if (ratio) {
    const k = ratio / aspect;
    const maxW = west ? ax : 1 - ax;
    const maxH = north ? ay : 1 - ay;
    if (Math.abs(dx) >= Math.abs(dy)) h = w / k;
    else w = h * k;
    if (w > maxW) {
      w = maxW;
      h = w / k;
    }
    if (h > maxH) {
      h = maxH;
      w = h * k;
    }
  }
  return clampCrop({ x: west ? ax - w : ax, y: north ? ay - h : ay, w, h });
}

/** `crop` on a frame of `width` × `height` pixels: whole pixels, at least one, inside the frame. */
export function cropPixels(crop: Crop, width: number, height: number): { x: number; y: number; width: number; height: number } {
  const x = clamp(Math.round(crop.x * width), 0, width - 1);
  const y = clamp(Math.round(crop.y * height), 0, height - 1);
  return {
    x,
    y,
    width: clamp(Math.round(crop.w * width), 1, width - x),
    height: clamp(Math.round(crop.h * height), 1, height - y),
  };
}

const frac = (n: number) => String(round(n));

/**
 * The ffmpeg `crop` filter for `crop`, in terms of the input's own size, with even sides (the 4:2:0 encoders need
 * them) and at least two pixels. Null when the crop keeps the whole frame.
 */
export function cropFilter(crop: Crop | null | undefined): string | null {
  if (isFullCrop(crop)) return null;
  const c = clampCrop(crop!);
  const side = (dim: 'iw' | 'ih', f: number) => `max(2\\,trunc(${dim}*${frac(f)}/2)*2)`;
  return `crop=${side('iw', c.w)}:${side('ih', c.h)}:trunc(iw*${frac(c.x)}):trunc(ih*${frac(c.y)})`;
}
