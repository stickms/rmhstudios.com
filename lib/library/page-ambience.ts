/**
 * RMH Studios — Library, what surrounds the open book when it is taken from the pages on show: their average colour, or
 * the pages themselves blurred. Also the re-inking of a page as pixels, for the places the page shader cannot reach.
 *
 * Pages are read at a thumbnail's size, once each, and every sum runs on those few hundred pixels.
 */

import { parseHex, relativeLuminance, toHex, type RGB } from '@/lib/appearance/contrast';
import { clamp } from '@/lib/core/math';
import { inkOn, inkPixel, type PaperColors } from './reader-look';

/** Pixels from the top left, four bytes each. */
export interface Pixels {
  width: number;
  height: number;
  data: Uint8ClampedArray;
}

/** A picture on a page, as fractions of the page from its top left corner. */
export type PictureBox = readonly [left: number, top: number, right: number, bottom: number];

/** As many pictures as the page shader keeps apart from the text. */
export const MAX_PICTURES = 8;
/** Smaller than this is a letter, a rule or an ornament, and takes the text colour. */
const SMALLEST = 0.004;
/** Pictures over this much of a page are the page: a scan, which is re-inked like any other. */
const SCAN = 0.6;

/** The pictures on a PDF page, from pdf.js's `imageCoordinates`: three corners each, as fractions of the page. */
export function pictureBoxes(corners: ArrayLike<number> | null | undefined): PictureBox[] {
  const boxes: { box: PictureBox; area: number }[] = [];
  for (let i = 0; i + 5 < (corners?.length ?? 0); i += 6) {
    const at = (k: number) => corners![i + k]!;
    const xs = [at(0), at(2), at(4), at(2) + at(4) - at(0)];
    const ys = [at(1), at(3), at(5), at(3) + at(5) - at(1)];
    const [left, right] = [clamp(Math.min(...xs), 0, 1), clamp(Math.max(...xs), 0, 1)];
    const [top, bottom] = [clamp(Math.min(...ys), 0, 1), clamp(Math.max(...ys), 0, 1)];
    boxes.push({ box: [left, top, right, bottom], area: (right - left) * (bottom - top) });
  }
  if (boxes.reduce((sum, { area }) => sum + area, 0) > SCAN) return [];
  return boxes
    .filter(({ area }) => area > SMALLEST)
    .sort((a, b) => b.area - a.area)
    .slice(0, MAX_PICTURES)
    .map(({ box }) => box);
}

/** Re-ink a page in place, as the page shader does: text and paper in `colors`, pictures as they were printed. */
export function inkPixels({ width, height, data }: Pixels, colors: PaperColors, pictures: readonly PictureBox[]): void {
  const paper = parseHex(colors.page);
  const light = relativeLuminance(colors.page) > 0.4;
  for (let i = 0, at = 0; i < data.length; i += 4, at += 1) {
    const x = ((at % width) + 0.5) / width;
    const y = (Math.floor(at / width) + 0.5) / height;
    const own = { r: data[i]!, g: data[i + 1]!, b: data[i + 2]! };
    let out: RGB;
    if (!pictures.some(([l, t, r, b]) => x >= l && x <= r && y >= t && y <= b)) out = inkPixel(own, colors);
    else if (light) out = { r: (own.r * paper.r) / 255, g: (own.g * paper.g) / 255, b: (own.b * paper.b) / 255 };
    else continue;
    data[i] = out.r;
    data[i + 1] = out.g;
    data[i + 2] = out.b;
  }
}

/** The mean colour of the pages. */
export function averageColor(pages: readonly Pixels[]): string | null {
  let count = 0;
  const sum = { r: 0, g: 0, b: 0 };
  for (const { data } of pages) {
    for (let i = 0; i < data.length; i += 4) {
      sum.r += data[i]!;
      sum.g += data[i + 1]!;
      sum.b += data[i + 2]!;
      count += 1;
    }
  }
  return count ? toHex({ r: sum.r / count, g: sum.g / count, b: sum.b / count }) : null;
}

/** The backdrop's own size. It is stretched over the window, and three passes of blur leave nothing finer to show. */
export const BACKDROP = { width: 48, height: 30 } as const;
/** Drawn this much larger before the browser stretches it, with its better filter, or the pixels show as a grid. */
export const BACKDROP_SCALE = 10;

function blurLine(from: Float32Array, to: Float32Array, start: number, step: number, count: number, radius: number) {
  for (let i = 0; i < count; i += 1) {
    let sum = 0;
    for (let d = -radius; d <= radius; d += 1) sum += from[start + clamp(i + d, 0, count - 1) * step]!;
    to[start + i * step] = sum / (radius * 2 + 1);
  }
}

/**
 * The pages side by side, stretched and blurred. Every pixel is held within reach of `average`, so ink that reads on
 * the average reads anywhere on the backdrop.
 */
export function blurredBackdrop(pages: readonly Pixels[], average: string): Pixels {
  const { width, height } = BACKDROP;
  const channels = [0, 1, 2].map((channel) => {
    let line = new Float32Array(width * height);
    for (let y = 0; y < height; y += 1) {
      for (let x = 0; x < width; x += 1) {
        const across = ((x + 0.5) / width) * pages.length;
        const page = pages[Math.min(pages.length - 1, Math.floor(across))]!;
        const px = Math.min(page.width - 1, Math.floor((across % 1) * page.width));
        const py = Math.min(page.height - 1, Math.floor(((y + 0.5) / height) * page.height));
        line[y * width + x] = page.data[(py * page.width + px) * 4 + channel]!;
      }
    }
    let other = new Float32Array(line.length);
    for (let pass = 0; pass < 3; pass += 1) {
      for (let y = 0; y < height; y += 1) blurLine(line, other, y * width, 1, width, 4);
      [line, other] = [other, line];
      for (let x = 0; x < width; x += 1) blurLine(line, other, x, width, height, 3);
      [line, other] = [other, line];
    }
    return line;
  });

  const mean = parseHex(average);
  const ink = relativeLuminance(inkOn(average));
  const data = new Uint8ClampedArray(width * height * 4);
  for (let i = 0; i < width * height; i += 1) {
    const own: RGB = { r: channels[0]![i]!, g: channels[1]![i]!, b: channels[2]![i]! };
    const towards = (t: number): RGB => ({
      r: own.r + (mean.r - own.r) * t,
      g: own.g + (mean.g - own.g) * t,
      b: own.b + (mean.b - own.b) * t,
    });
    const reads = (color: RGB) => {
      const light = relativeLuminance(toHex(color));
      return (Math.max(light, ink) + 0.05) / (Math.min(light, ink) + 0.05) >= 4.5;
    };
    let color = own;
    if (!reads(own)) {
      // As little of the average as it takes, found by halving, so neighbours stay close to one another.
      let [less, enough] = [0, 1];
      for (let step = 0; step < 6; step += 1) {
        const t = (less + enough) / 2;
        if (reads(towards(t))) enough = t;
        else less = t;
      }
      color = towards(enough);
    }
    data.set([color.r, color.g, color.b, 255], i * 4);
  }
  return { width, height, data };
}

/** A page of the store, small and the right way up. The stores keep pages upside down for the GPU. */
export function pagePixels(page: CanvasImageSource & { width: number; height: number }, width = 40): Pixels | null {
  if (!page.width || !page.height) return null;
  const height = Math.max(1, Math.round((width * page.height) / page.width));
  const canvas = document.createElement('canvas');
  canvas.width = width;
  canvas.height = height;
  const ctx = canvas.getContext('2d');
  if (!ctx) return null;
  ctx.imageSmoothingQuality = 'medium';
  ctx.translate(0, height);
  ctx.scale(1, -1);
  ctx.drawImage(page, 0, 0, width, height);
  return { width, height, data: ctx.getImageData(0, 0, width, height).data };
}
