/** Lines read from a page that is a picture: how each looks, so that what replaces it matches. */
import type { TextItem } from '@/lib/toolbox/pdf/edits';
import type { Point } from '@/lib/toolbox/pdf/geometry';
import { isRtl } from '@/lib/toolbox/pdf/direction';
import type { Family } from '@/lib/toolbox/pdf/lines';
import { findInk, likeness, type LineInk, type Raster } from '@/lib/toolbox/pdf/paper';
import type { ReadWords } from '@/lib/toolbox/pdf/write';
import { cssFont, loadFace, metricsOf, type Face } from './fonts';

/** In points of the page's frame: the middle of the line, its size along and across it, and its turn. */
export interface ReadBox {
  text: string;
  x: number;
  y: number;
  width: number;
  height: number;
  angle: number;
}

const FACES: readonly Face[] = (['sans', 'serif', 'mono'] satisfies Family[]).flatMap((family) => [false, true].flatMap((bold) => [false, true].map((italic) => ({ family, bold, italic }))));

/** Both the scan and each face are drawn this high to be compared. */
const COMPARED_AT = 48;
const WIDEST = 1600;

function coverOf(canvas: HTMLCanvasElement): Float32Array {
  const { data } = canvas.getContext('2d', { willReadFrequently: true })!.getImageData(0, 0, canvas.width, canvas.height);
  return Float32Array.from({ length: canvas.width * canvas.height }, (_, i) => data[i * 4 + 3]! / 255);
}

function sheet(width: number, height: number): [HTMLCanvasElement, CanvasRenderingContext2D] {
  const canvas = document.createElement('canvas');
  canvas.width = width;
  canvas.height = height;
  return [canvas, canvas.getContext('2d', { willReadFrequently: true })!];
}

/** The face whose letters fall on the scan's own the best. */
function faceOf(text: string, raster: Raster, ink: LineInk): Face {
  const [w, h] = [ink.right - ink.left, ink.bottom - ink.top];
  const width = Math.max(8, Math.min(WIDEST, Math.round((w / h) * COMPARED_AT)));
  const [full, fullPen] = sheet(raster.width, raster.height);
  const alpha = new ImageData(raster.width, raster.height);
  ink.cover.forEach((c, i) => (alpha.data[i * 4 + 3] = c * 255));
  fullPen.putImageData(alpha, 0, 0);
  const [canvas, pen] = sheet(width, COMPARED_AT);
  pen.drawImage(full, ink.left, ink.top, w, h, 0, 0, width, COMPARED_AT);
  const seen = coverOf(canvas);
  const rtl = isRtl(text);
  let best: { face: Face; score: number } = { face: FACES[0]!, score: -Infinity };
  for (const face of FACES) {
    const m = metricsOf(text, { ...face, rtl });
    const [emWidth, emHeight] = [m.right - m.left, m.top + m.bottom];
    if (!(emWidth > 0) || !(emHeight > 0)) continue;
    const px = COMPARED_AT / emHeight;
    const stretch = width / (emWidth * px);
    pen.setTransform(1, 0, 0, 1, 0, 0);
    pen.clearRect(0, 0, width, COMPARED_AT);
    pen.setTransform(stretch, 0, 0, 1, 0, 0);
    pen.font = cssFont(face, px);
    pen.textAlign = 'left';
    pen.direction = rtl ? 'rtl' : 'ltr';
    pen.fillText(text, -m.left * px, m.top * px);
    // A plain face wins where two are as good: most text is in one.
    const score = likeness(seen, coverOf(canvas)) - 0.5 * Math.abs(Math.log(stretch)) - (face.bold ? 0.01 : 0) - (face.italic ? 0.02 : 0);
    if (score > best.score) best = { face, score };
  }
  return best.face;
}

/**
 * A text item that stands in for the line in `raster`, which is `box` of the page turned level and drawn at `scale`.
 * Null when there is no ink in it.
 */
export async function itemOf(box: ReadBox, raster: Raster, scale: number): Promise<Omit<TextItem, 'id'> | null> {
  const ink = findInk(raster);
  if (!ink) return null;
  const face = faceOf(box.text, raster, ink);
  await loadFace(face);
  const rtl = isRtl(box.text);
  const m = metricsOf(box.text, { ...face, rtl });
  const size = (ink.bottom - ink.top) / scale / Math.max(0.1, m.top + m.bottom);
  const stretch = Math.max(0.7, Math.min(1.4, (ink.right - ink.left) / scale / Math.max(0.05, m.right - m.left) / size));
  const [cos, sin] = [Math.cos(box.angle), Math.sin(box.angle)];
  /** From pixels of the raster to the page. */
  const at = (x: number, y: number): Point => {
    const [dx, dy] = [x / scale - raster.width / scale / 2, y / scale - raster.height / scale / 2];
    return { x: box.x + dx * cos - dy * sin, y: box.y + dx * sin + dy * cos };
  };
  const left = ink.left - m.left * size * stretch * scale;
  const start = at(rtl ? left + m.width * size * stretch * scale : left, ink.top + m.top * size * scale);
  const pad = Math.max(1.5, (ink.bottom - ink.top) * 0.08);
  const [l, t, r, b] = [ink.left - pad, ink.top - pad, ink.right + pad, ink.bottom + pad];
  return {
    kind: 'text', text: box.text, x: start.x, y: start.y, angle: box.angle, size: Math.round(size * 100) / 100, ...face, color: ink.color, own: null, stretch, tracking: 0, wordGap: null, rtl,
    replaces: { glyphs: [], areas: [[at(l, t), at(r, t), at(r, b), at(l, b)]] },
  };
}

/** The share of a read box's height that is above the line the letters stand on, and the letters' size as a share of it. */
const LINE_AT = 0.72;
const LETTERS = 0.72;

/** A read line as words to be searched, set over the picture of it. */
export function wordsOf(box: ReadBox): ReadWords {
  const [cos, sin] = [Math.cos(box.angle), Math.sin(box.angle)];
  const [dx, dy] = [-box.width / 2, box.height * (LINE_AT - 0.5)];
  return { text: box.text, x: box.x + dx * cos - dy * sin, y: box.y + dx * sin + dy * cos, angle: box.angle, size: box.height * LETTERS, width: box.width };
}
