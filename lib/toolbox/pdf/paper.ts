/** Works on the pixels of a scan: finds the ink of a line, and puts paper where there was ink. */
import { inside, type Point } from './geometry';

/** RGBA. */
export interface Raster {
  width: number;
  height: number;
  data: Uint8ClampedArray;
}

const lightness = (d: Uint8ClampedArray, p: number) => 0.299 * d[p]! + 0.587 * d[p + 1]! + 0.114 * d[p + 2]!;
/** Thin letters are blurred by the scan all through, so their ink is nearer the dark end of what is there. */
const darkest = (values: number[]): number => values.sort((a, b) => a - b)[Math.floor(values.length / 6)] ?? 0;
const middle = (values: number[]): number => values.sort((a, b) => a - b)[values.length >> 1] ?? 0;

/** The value that best splits `values` (0 to 255) in two, by Otsu's method. */
export function splitOf(values: Iterable<number>): number {
  const counts = new Array<number>(256).fill(0);
  let total = 0;
  let sum = 0;
  for (const v of values) {
    const n = Math.max(0, Math.min(255, Math.round(v)));
    counts[n]!++;
    total++;
    sum += n;
  }
  let below = 0;
  let sumBelow = 0;
  let best = 0;
  let from = 127;
  let to = 127;
  for (let n = 0; n < 256; n++) {
    below += counts[n]!;
    if (!below || below === total) continue;
    sumBelow += n * counts[n]!;
    const apart = below * (total - below) * (sumBelow / below - (sum - sumBelow) / (total - below)) ** 2;
    if (apart > best * 1.000001) {
      best = apart;
      from = to = n;
    } else if (best && apart >= best * 0.999999) to = n;
  }
  // Every value between two clean groups splits them as well as any other: the middle of those.
  return (from + to) / 2 + 0.5;
}

/** A colour that changes evenly over an area, as light falls on a page, and the grain left over. */
interface Paper {
  at: (x: number, y: number, channel: number) => number;
  grain: Int16Array;
}

function solve(m: number[][]): number[] {
  for (let i = 0; i < 3; i++) {
    const pivot = m[i]![i]!;
    if (Math.abs(pivot) < 1e-9) return [0, 0, 0];
    for (let j = 0; j < 3; j++) {
      if (i === j) continue;
      const k = m[j]![i]! / pivot;
      for (let c = i; c < 4; c++) m[j]![c]! -= k * m[i]![c]!;
    }
  }
  return m.map((row, i) => row[3]! / row[i]!);
}

/** The most pixels looked at for the paper's colour. */
const MOST_SAMPLES = 20_000;

function paperAround(raster: Raster, corners: readonly Point[], box: Box): Paper {
  const { data, width } = raster;
  const step = Math.max(1, Math.floor(Math.sqrt(((box.right - box.left) * (box.bottom - box.top)) / MOST_SAMPLES)));
  const ring: number[] = [];
  const all: number[] = [];
  for (let y = box.top; y < box.bottom; y += step) {
    for (let x = box.left; x < box.right; x += step) {
      const p = (y * width + x) * 4;
      all.push(p);
      if (!inside({ x: x + 0.5, y: y + 0.5 }, corners)) ring.push(p);
    }
  }
  // What surrounds the area says which of its colours is the paper.
  const from = ring.length > 40 ? ring : all;
  const usual = middle(from.map((p) => lightness(data, p)));
  const spread = middle(from.map((p) => Math.abs(lightness(data, p) - usual)));
  const near = Math.max(14, Math.min(48, spread * 4));
  const samples = all.filter((p) => Math.abs(lightness(data, p) - usual) <= near);

  const planes = [0, 1, 2].map((channel) => {
    const m = [[0, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0]];
    for (const p of samples) {
      const i = p >> 2;
      const row = [1, (i % width) - box.left, Math.floor(i / width) - box.top];
      const value = data[p + channel]!;
      for (let a = 0; a < 3; a++) {
        for (let b = 0; b < 3; b++) m[a]![b]! += row[a]! * row[b]!;
        m[a]![3]! += row[a]! * value;
      }
    }
    return samples.length < 12 ? [data[(samples[0] ?? all[0] ?? 0) + channel] ?? 255, 0, 0] : solve(m);
  });
  const at = (x: number, y: number, channel: number) => planes[channel]![0]! + planes[channel]![1]! * (x - box.left) + planes[channel]![2]! * (y - box.top);
  const grain = Int16Array.from(samples, (p) => {
    const i = p >> 2;
    const off = [0, 1, 2].reduce((sum, c) => sum + data[p + c]! - at(i % width, Math.floor(i / width), c), 0) / 3;
    return Math.max(-10, Math.min(10, Math.round(off)));
  });
  return { at, grain };
}

interface Box {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

function boxOf(corners: readonly Point[], margin: number, { width, height }: { width: number; height: number }): Box {
  const xs = corners.map((p) => p.x);
  const ys = corners.map((p) => p.y);
  return {
    left: Math.max(0, Math.floor(Math.min(...xs) - margin)),
    top: Math.max(0, Math.floor(Math.min(...ys) - margin)),
    right: Math.min(width, Math.ceil(Math.max(...xs) + margin)),
    bottom: Math.min(height, Math.ceil(Math.max(...ys) + margin)),
  };
}

function eachInside(raster: { width: number; height: number }, corners: readonly Point[], visit: (p: number, x: number, y: number) => void): void {
  const box = boxOf(corners, 0, raster);
  for (let y = box.top; y < box.bottom; y++) for (let x = box.left; x < box.right; x++) if (inside({ x: x + 0.5, y: y + 0.5 }, corners)) visit((y * raster.width + x) * 4, x, y);
}

const shortSide = (c: readonly Point[]) => Math.min(Math.hypot(c[1]!.x - c[0]!.x, c[1]!.y - c[0]!.y), Math.hypot(c[2]!.x - c[1]!.x, c[2]!.y - c[1]!.y));

/** Paints the paper around `corners` over what is inside them, its shading and its grain with it. */
export function fillWithPaper(raster: Raster, corners: readonly Point[]): void {
  const paper = paperAround(raster, corners, boxOf(corners, Math.max(4, Math.min(24, shortSide(corners) * 0.3)), raster));
  const { data } = raster;
  let turn = 1;
  eachInside(raster, corners, (p, x, y) => {
    turn = (turn * 48271) % 2147483647;
    const grain = paper.grain[turn % Math.max(1, paper.grain.length)] ?? 0;
    for (let c = 0; c < 3; c++) data[p + c] = paper.at(x, y, c) + grain;
    data[p + 3] = 255;
  });
}

/** Makes what is inside `corners` clear. */
export function clear(raster: Raster, corners: readonly Point[]): void {
  eachInside(raster, corners, (p) => raster.data.fill(0, p, p + 4));
}

/** The colour of the paper around `corners`, as `#rrggbb`. */
export function paperColor(raster: Raster, corners: readonly Point[]): string {
  const box = boxOf(corners, 6, raster);
  if (box.right <= box.left || box.bottom <= box.top) return '#ffffff';
  const paper = paperAround(raster, corners, box);
  const x = (box.left + box.right) / 2;
  const y = (box.top + box.bottom) / 2;
  return hex([0, 1, 2].map((c) => paper.at(x, y, c)));
}

const hex = (rgb: readonly number[]) => `#${rgb.map((v) => Math.max(0, Math.min(255, Math.round(v))).toString(16).padStart(2, '0')).join('')}`;

/** A line's ink in a picture where the line is level: its edges in pixels, and how much of each pixel is ink, 0 to 1. */
export interface LineInk extends Box {
  color: string;
  cover: Float32Array;
}

/** Null when there is nothing but paper. */
export function findInk(raster: Raster): LineInk | null {
  const { width, height, data } = raster;
  const light = new Float32Array(width * height);
  for (let i = 0; i < light.length; i++) light[i] = lightness(data, i * 4);
  const split = splitOf(light);
  const [dark, bright] = [light.filter((v) => v < split), light.filter((v) => v >= split)].map((side) => middle([...side])) as [number, number];
  if (bright - dark < 24) return null;
  const paperIsBright = light.reduce((n, v) => n + (v >= split ? 1 : 0), 0) * 2 >= light.length;
  const [paper, ink] = paperIsBright ? [bright, dark] : [dark, bright];
  const cover = light.map((v) => Math.max(0, Math.min(1, (v - paper) / (ink - paper))));

  const rows = Array.from({ length: height }, (_, y) => {
    let n = 0;
    for (let x = 0; x < width; x++) if (cover[y * width + x]! > 0.5) n++;
    return n;
  });
  // The line is the rows around the middle; those of its neighbours are beyond a gap.
  const least = Math.max(1, width * 0.002);
  const has = (y: number) => rows[y]! >= least;
  const gap = Math.max(1, Math.round(height * 0.09));
  const busiest = rows.reduce((best, n, y) => (y > height * 0.2 && y < height * 0.8 && n > rows[best]! ? y : best), height >> 1);
  if (!has(busiest)) return null;
  const reach = (by: 1 | -1) => {
    let edge = busiest;
    for (let y = busiest; y >= 0 && y < height && Math.abs(y - edge) <= gap; y += by) if (has(y)) edge = y;
    return edge;
  };
  const [top, bottom] = [reach(-1), reach(1) + 1];
  let left = width;
  let right = 0;
  for (let x = 0; x < width; x++) {
    let n = 0;
    for (let y = top; y < bottom; y++) if (cover[y * width + x]! > 0.5) n++;
    if (!n) continue;
    left = Math.min(left, x);
    right = x + 1;
  }
  if (right - left < 1 || bottom - top < 2) return null;

  // The ink's colour is that of the middles of its strokes: their edges are half paper.
  const strongest: number[] = [];
  for (const least of [0.85, 0.5]) {
    if (strongest.length) break;
    for (let y = top; y < bottom; y++) for (let x = left; x < right; x++) if (cover[y * width + x]! >= least) strongest.push((y * width + x) * 4);
  }
  return { left, top, right, bottom, color: hex([0, 1, 2].map((c) => darkest(strongest.map((p) => data[p + c]!)))), cover };
}

/** How alike two pictures of ink are, 1 for the same. */
export function likeness(a: Float32Array, b: Float32Array): number {
  let [ab, aa, bb] = [0, 0, 0];
  for (let i = 0; i < a.length; i++) {
    ab += a[i]! * b[i]!;
    aa += a[i]! * a[i]!;
    bb += b[i]! * b[i]!;
  }
  return aa && bb ? ab / Math.sqrt(aa * bb) : 0;
}

/** Whether a picture is only black and white, as a fax or a scanned text page is. */
export function isTwoTone({ data }: Raster): boolean {
  let between = 0;
  for (let p = 0; p < data.length; p += 4) {
    const v = data[p]!;
    if (Math.abs(v - data[p + 1]!) > 4 || Math.abs(v - data[p + 2]!) > 4 || (v > 8 && v < 247)) between++;
  }
  return between * 4 < data.length * 0.0005;
}

/** One bit for each pixel, rows padded to a byte, as PDF packs them. */
export function bitsOf({ width, height, data }: Raster, isOne: (p: number, data: Uint8ClampedArray) => boolean): Uint8Array<ArrayBuffer> {
  const row = (width + 7) >> 3;
  const out = new Uint8Array(row * height);
  for (let y = 0; y < height; y++) for (let x = 0; x < width; x++) if (isOne((y * width + x) * 4, data)) out[y * row + (x >> 3)]! |= 128 >> (x & 7);
  return out;
}
