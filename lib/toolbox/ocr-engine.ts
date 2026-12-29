/**
 * PaddleOCR's two steps, without its SDK (which brings OpenCV, 11 MB): one network finds the lines of text in a
 * picture, another reads each line. What runs them is passed in: `ocr.worker.ts` does on the site.
 */
import { findBoxes, type TextBox } from './ocr-boxes';
import { layOut, type ReadLine } from './ocr-layout';

/** RGBA pixels, as a canvas gives them, with nothing transparent. */
export interface Pixels {
  width: number;
  height: number;
  data: Uint8Array | Uint8ClampedArray;
}

/** Runs a network on one input, and gives its one output. */
export type Network = (input: Float32Array, shape: readonly [1, 3, number, number]) => Promise<{ data: Float32Array; dims: readonly number[] }>;

/** Reads the line under `box`. Its confidence is from 0 to 1. */
export type LineReader = (pixels: Pixels, box: TextBox) => Promise<{ text: string; confidence: number }>;

export interface OcrResult {
  text: string;
  /** 0 to 100. */
  confidence: number;
  /** Each line by itself, its box turned to how it reads. */
  lines: readonly ReadLine[];
}

/** What each colour is less, then divided by, in blue, green, red: the order both networks were trained with. */
type Levels = readonly (readonly [less: number, over: number])[];
const FINDING: Levels = [[0.485, 0.229], [0.456, 0.224], [0.406, 0.225]];
const READING: Levels = [[0.5, 0.5], [0.5, 0.5], [0.5, 0.5]];
const PLAIN: Levels = [[0, 1], [0, 1], [0, 1]];

/** The part of a picture under `box`, turned level and drawn at `width` by `height`, as a network takes it. `room` widens it with grey. */
function draw(pixels: Pixels, box: TextBox, width: number, height: number, levels: Levels, room = width): Float32Array {
  const out = new Float32Array(3 * height * room);
  const cos = Math.cos(box.angle);
  const sin = Math.sin(box.angle);
  const stepX = box.width / width;
  const stepY = box.height / height;
  // A picture made much smaller is averaged, or thin strokes fall between the samples.
  const nx = Math.min(4, Math.max(1, Math.round(stepX / 1.5)));
  const ny = Math.min(4, Math.max(1, Math.round(stepY / 1.5)));
  const { data } = pixels;
  const lastX = pixels.width - 1;
  const lastY = pixels.height - 1;
  const share = 1 / (255 * nx * ny);
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      let [r, g, b] = [0, 0, 0];
      for (let j = 0; j < ny; j++) {
        const v = (y + (j + 0.5) / ny) * stepY - box.height / 2;
        for (let i = 0; i < nx; i++) {
          const u = (x + (i + 0.5) / nx) * stepX - box.width / 2;
          const px = Math.min(lastX, Math.max(0, box.x + u * cos - v * sin - 0.5));
          const py = Math.min(lastY, Math.max(0, box.y + u * sin + v * cos - 0.5));
          const x0 = Math.floor(px);
          const y0 = Math.floor(py);
          const fx = px - x0;
          const fy = py - y0;
          const right = x0 < lastX ? 4 : 0;
          const p = (y0 * pixels.width + x0) * 4;
          const q = y0 < lastY ? p + pixels.width * 4 : p;
          const [a, c, d, e] = [(1 - fx) * (1 - fy), fx * (1 - fy), (1 - fx) * fy, fx * fy];
          r += data[p]! * a + data[p + right]! * c + data[q]! * d + data[q + right]! * e;
          g += data[p + 1]! * a + data[p + right + 1]! * c + data[q + 1]! * d + data[q + right + 1]! * e;
          b += data[p + 2]! * a + data[p + right + 2]! * c + data[q + 2]! * d + data[q + right + 2]! * e;
        }
      }
      const at = y * room + x;
      out[at] = (b * share - levels[0]![0]) / levels[0]![1];
      out[at + height * room] = (g * share - levels[1]![0]) / levels[1]![1];
      out[at + 2 * height * room] = (r * share - levels[2]![0]) / levels[2]![1];
    }
  }
  return out;
}

/** The same with its colours, blue then green then red, from 0 to 1. */
export const drawLine = (pixels: Pixels, box: TextBox, width: number, height: number): Float32Array => draw(pixels, box, width, height, PLAIN);

/** Lines are looked for at about this many pixels: enough for small print on a page, and quick on a phone. */
const FIND_AT = 2_500_000;
/** The finding network halves its input five times. */
const MULTIPLE = 32;

async function findLines(find: Network, pixels: Pixels): Promise<TextBox[]> {
  const k = Math.min(1, Math.sqrt(FIND_AT / (pixels.width * pixels.height)));
  const size = (n: number) => Math.max(MULTIPLE, Math.round((n * k) / MULTIPLE) * MULTIPLE);
  const width = size(pixels.width);
  const height = size(pixels.height);
  const page = { x: pixels.width / 2, y: pixels.height / 2, width: pixels.width, height: pixels.height, angle: 0 };
  const { data } = await find(draw(pixels, page, width, height, FINDING), [1, 3, height, width]);
  const kx = pixels.width / width;
  const ky = pixels.height / height;
  // The two scales differ by under a line's height, so a tilt is kept as it is.
  return findBoxes(data, width, height).map((b) => ({ x: (b.x + 0.5) * kx, y: (b.y + 0.5) * ky, width: b.width * kx, height: b.height * ky, angle: b.angle }));
}

/** The reading network's own height, and the widths it was trained between. */
const LINE_HEIGHT = 48;
const NARROWEST = 320;
const WIDEST = 3200;

/** The characters in the network's output: its likeliest at each step, once per run, without the blanks (0). */
export function decode({ data, dims }: { data: Float32Array; dims: readonly number[] }, alphabet: readonly string[]): { text: string; confidence: number } {
  const [, steps, classes] = dims as [number, number, number];
  let text = '';
  let sum = 0;
  let count = 0;
  let last = 0;
  for (let t = 0; t < steps; t++) {
    let best = 0;
    for (let c = 1; c < classes; c++) if (data[t * classes + c]! > data[t * classes + best]!) best = c;
    if (best !== 0 && best !== last) {
      // One past the alphabet is the space.
      text += alphabet[best - 1] ?? ' ';
      sum += data[t * classes + best]!;
      count++;
    }
    last = best;
  }
  return { text: text.trim(), confidence: count ? sum / count : 0 };
}

/** Cyrillic letters that look like Latin ones, as the Cyrillic network mixes them up in an address or an English name. */
const LOOKALIKES: Readonly<Record<string, string>> = {
  а: 'a', е: 'e', о: 'o', р: 'p', с: 'c', у: 'y', х: 'x', і: 'i', ј: 'j', ѕ: 's', к: 'k', т: 'm', п: 'n', г: 'r', А: 'A', В: 'B', Е: 'E', К: 'K', М: 'M', Н: 'H', О: 'O', Р: 'P', С: 'C', Т: 'T', Х: 'X', У: 'Y', І: 'I',
};
const CYRILLIC = /\p{Script=Cyrillic}/gu;

/** `text` with each word that has a Latin letter in it all in Latin letters, where it can be. */
export const oneScript = (text: string): string =>
  text.replace(/\S+/g, (word) => (/[a-zA-Z]/.test(word) && (word.match(CYRILLIC) ?? []).every((c) => LOOKALIKES[c]) ? word.replace(CYRILLIC, (c) => LOOKALIKES[c]!) : word));

/** Reads with a PaddleOCR network. `alphabet` is the characters it knows, in the order of its output. */
export function networkReader(run: Network, alphabet: readonly string[]): LineReader {
  return async (pixels, box) => {
    const width = Math.min(WIDEST, Math.max(8, Math.round((box.width / box.height) * LINE_HEIGHT)));
    const room = Math.max(NARROWEST, width);
    const line = decode(await run(draw(pixels, box, width, LINE_HEIGHT, READING, room), [1, 3, LINE_HEIGHT, room]), alphabet);
    return { ...line, text: oneScript(line.text) };
  };
}

/** A line less sure than this is likely not text. */
const LEAST = 0.5;

const quarterTurn = (box: TextBox): TextBox => ({ ...box, width: box.height, height: box.width, angle: box.angle - Math.PI / 2 });

/** The text in a picture, and how sure the network is of it. */
export async function readText(find: Network, readLine: LineReader, pixels: Pixels, onProgress: (done: number) => void = () => {}): Promise<OcrResult> {
  const boxes = await findLines(find, pixels);
  const asFound: ReadLine[] = [];
  const lines: ReadLine[] = [];
  let sum = 0;
  let count = 0;
  for (const [i, found] of boxes.entries()) {
    let box = found;
    let line = await readLine(pixels, box);
    // Taller than wide: one narrow letter, or a line running up or down the page.
    if (box.height > box.width * 1.5) {
      for (const turned of [quarterTurn(found), { ...quarterTurn(found), angle: found.angle + Math.PI / 2 }]) {
        const other = await readLine(pixels, turned);
        if (other.confidence * other.text.length > line.confidence * line.text.length) [line, box] = [other, turned];
      }
    }
    onProgress((i + 1) / boxes.length);
    if (!line.text || line.confidence < LEAST) continue;
    asFound.push({ box: found, text: line.text });
    lines.push({ box, text: line.text });
    sum += line.confidence * line.text.length;
    count += line.text.length;
  }
  return { text: layOut(asFound), confidence: count ? Math.round((sum / count) * 100) : 0, lines };
}
