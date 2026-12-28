/**
 * Reads the lines `ocr-engine.ts` finds in Arabic script, with Tesseract: PaddleOCR's own Arabic network leaves out
 * the numbers in a line set in a book face. This is tesseract.js's compiled module without its wrapper, which fetches
 * from a CDN by default and builds paths that files under this site's own names do not fit.
 */
import { drawLine, type LineReader } from './ocr-engine';

/** The parts used of the compiled `TessBaseAPI`. */
interface TesseractApi {
  Init(path: null, languages: string, engine: number): number;
  SetVariable(name: string, value: string): boolean;
  /** Reads `/input`. `exif` is a photo's orientation tag, `angle` in radians. Returns 1 when it cannot. */
  SetImageFile(exif: number, angle: number): number;
  Recognize(monitor: null): number;
  GetUTF8Text(): string;
  MeanTextConf(): number;
}

export interface TesseractCore {
  FS: { writeFile(path: string, data: Uint8Array): void };
  TessBaseAPI: new () => TesseractApi;
}

/** What the compiled module is started with. */
export interface TesseractOptions {
  wasmBinary: ArrayBuffer | Uint8Array;
  print?: (line: string) => void;
  printErr?: (line: string) => void;
}

const LSTM_ONLY = 1;
const ONE_LINE = '7';
/** The size its Arabic was read best at, on two faces at three sizes, and the paper it wants around a line. */
const LINE_HEIGHT = 40;
const PAPER = 12;

/** A line as a PGM file, the plainest one Tesseract opens: grey, dark on light whichever way it was. */
export function toPgm(line: Float32Array, width: number, height: number): Uint8Array {
  const size = width * height;
  const grey = new Uint8Array(size);
  for (let i = 0; i < size; i++) grey[i] = 255 * (line[i]! * 0.114 + line[i + size]! * 0.587 + line[i + 2 * size]! * 0.299);
  const sorted = grey.toSorted();
  // Most of a line is what it is written on.
  const paper = sorted[size >> 1]!;
  const dark = paper < (sorted[size >> 6]! + sorted[size - 1 - (size >> 6)]!) / 2;
  const w = width + 2 * PAPER;
  const h = height + 2 * PAPER;
  const head = new TextEncoder().encode(`P5\n${w} ${h}\n255\n`);
  const out = new Uint8Array(head.length + w * h).fill(dark ? 255 - paper : paper);
  out.set(head);
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const value = grey[y * width + x]!;
      out[head.length + (y + PAPER) * w + x + PAPER] = dark ? 255 - value : value;
    }
  }
  return out;
}

/** The marks Tesseract puts around a change of direction. Nobody wants them in copied text. */
const DIRECTION_MARKS = /[\u200e\u200f\u202a-\u202e]/g;

/** Whether a word of the Arabic model's is one: it also makes Latin letters into digits with the odd Arabic letter between. */
const isArabic = (word: string) => (word.match(/\p{Script=Arabic}/gu)?.length ?? 0) * 2 >= word.length;

const LATIN = /[a-zA-Z]/;

/** Words of a line read in the other direction, turned about, with each run of Latin words kept as it is. */
function turned(words: readonly string[]): string[] {
  const out: string[] = [];
  for (let i = words.length - 1; i >= 0; i--) {
    const last = i;
    while (i > 0 && LATIN.test(words[i]!) && LATIN.test(words[i - 1]!)) i--;
    out.push(...words.slice(i, last + 1));
  }
  return out;
}

/** The longest run of words in common, in order, from each pair of places in `a` and `b` on. */
function inCommon(a: readonly string[], b: readonly string[]): number[][] {
  const table = Array.from({ length: a.length + 1 }, () => new Array<number>(b.length + 1).fill(0));
  for (let i = a.length - 1; i >= 0; i--) {
    for (let j = b.length - 1; j >= 0; j--) table[i]![j] = a[i] === b[j] ? table[i + 1]![j + 1]! + 1 : Math.max(table[i + 1]![j]!, table[i]![j + 1]!);
  }
  return table;
}

/**
 * One reading out of two. In `arabic`, by the Arabic model alone, the Arabic is right and English is noise. In `both`,
 * with the English model beside it, English is right, but an Arabic word may come out as an English one and a line of
 * the two may come out back to front. So where they differ, `both` is taken only for what is noise in `arabic`.
 */
export function bestOf(arabic: string, both: string): string {
  const a = arabic.split(/\s+/).filter(Boolean);
  let b = both.split(/\s+/).filter(Boolean);
  let common = inCommon(a, b);
  const other = turned(b);
  const otherCommon = inCommon(a, other);
  if (otherCommon[0]![0]! > common[0]![0]!) [b, common] = [other, otherCommon];
  const out: string[] = [];
  let [i, j] = [0, 0];
  while (i < a.length || j < b.length) {
    if (i < a.length && a[i] === b[j]) {
      out.push(a[i]!);
      i++;
      j++;
      continue;
    }
    const [fromA, fromB] = [i, j];
    while ((i < a.length || j < b.length) && !(i < a.length && a[i] === b[j])) {
      if (j >= b.length || (i < a.length && common[i + 1]![j]! >= common[i]![j + 1]!)) i++;
      else j++;
    }
    const mine = a.slice(fromA, i);
    const theirs = b.slice(fromB, j);
    out.push(...(theirs.some((word) => LATIN.test(word)) && !mine.some(isArabic) ? theirs : mine));
  }
  return out.join(' ');
}

/** Whether a line is written in Arabic, whatever else is in it. */
function inArabic(line: string): boolean {
  const words = line.split(/\s+/);
  const arabic = words.filter((word) => /\p{Script=Arabic}/u.test(word)).length;
  return arabic > 0 && arabic >= words.filter((word) => LATIN.test(word)).length;
}

export function arabicReader(core: TesseractCore, models: { ara: Uint8Array; eng: Uint8Array }): LineReader {
  core.FS.writeFile('ara.traineddata', models.ara);
  core.FS.writeFile('eng.traineddata', models.eng);
  const start = (languages: string) => {
    const api = new core.TessBaseAPI();
    if (api.Init(null, languages, LSTM_ONLY) !== 0) throw new Error(`Tesseract could not start with ${languages}`);
    api.SetVariable('tessedit_pageseg_mode', ONE_LINE);
    return () => {
      if (api.SetImageFile(1, 0) === 1) throw new Error('Tesseract could not open the line');
      api.Recognize(null);
      return { text: api.GetUTF8Text().replace(DIRECTION_MARKS, '').trim(), confidence: api.MeanTextConf() / 100 };
    };
  };
  const arabic = start('ara');
  const both = start('ara+eng');
  return async (pixels, box) => {
    const width = Math.max(8, Math.round((box.width / box.height) * LINE_HEIGHT));
    core.FS.writeFile('/input', toPgm(drawLine(pixels, box, width, LINE_HEIGHT), width, LINE_HEIGHT));
    const [one, other] = [arabic(), both()];
    // A line of English or of numbers. The Arabic model's noise for one has Arabic words in it, which would be kept.
    if (!inArabic(other.text) && other.confidence > one.confidence) return other;
    return { text: bestOf(one.text, other.text), confidence: Math.max(one.confidence, other.confidence) };
  };
}
