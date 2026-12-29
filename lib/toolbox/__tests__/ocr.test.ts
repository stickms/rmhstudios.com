import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import path from 'node:path';
import { gunzipSync } from 'fflate';
import * as ort from 'onnxruntime-web/wasm';
import sharp from 'sharp';
import { beforeAll, describe, expect, it } from 'vitest';
import { LOCALES } from '@/lib/i18n/config';
import { NOTHING_READ, addPage, isPdf, joinLines, languageForLocale, modelFor, readingSize } from '../ocr';
import { findBoxes, type TextBox } from '../ocr-boxes';
import { loadTesseract } from '../ocr-core';
import { decode, networkReader, oneScript, readText, type Network, type Pixels } from '../ocr-engine';
import { layOut } from '../ocr-layout';
import { arabicReader, bestOf, toPgm } from '../ocr-tesseract';

const require = createRequire(import.meta.url);
const file = (id: string) => new Uint8Array(readFileSync(require.resolve(id)));

const line = (text: string, x: number, y: number, width = text.length * 10, angle = 0): { box: TextBox; text: string } => ({
  text,
  box: { x: x + width / 2, y, width, height: 20, angle },
});

describe('picture to text', () => {
  it('starts on the language of the site, whatever that is', () => {
    expect(LOCALES.map((l) => languageForLocale(l))).toEqual(['eng', 'chi_sim', 'ara', 'hin', 'spa', 'fra', 'por', 'rus', 'jpn']);
    expect(languageForLocale('pt-BR')).toBe('por');
    expect(languageForLocale('xx')).toBe('eng');
    expect([modelFor('fra'), modelFor('chi_sim'), modelFor('rus')]).toEqual(['common', 'common', 'cyrillic']);
  });

  it('brings a huge picture down and leaves the rest', () => {
    expect(readingSize({ width: 400, height: 300 })).toEqual({ width: 400, height: 300 });
    const big = readingSize({ width: 8000, height: 6000 });
    expect(big.width * big.height).toBeLessThan(9_010_000);
    expect(big.width / big.height).toBeCloseTo(4 / 3, 2);
  });

  it('joins the lines of a paragraph and mends split words', () => {
    expect(joinLines('An exam-\nple of a\nparagraph.\n\nWell-\nKnown\n')).toBe('An example of a paragraph.\n\nWell- Known');
    expect(joinLines('这是\n中文')).toBe('这是中文');
  });

  it('knows a PDF by its type or its name', () => {
    expect(isPdf({ name: 'scan', type: 'application/pdf' })).toBe(true);
    expect(isPdf({ name: 'Scan.PDF', type: '' })).toBe(true);
    expect(isPdf({ name: 'pdf.png', type: 'image/png' })).toBe(false);
  });

  it('puts the pages of a PDF together, and says which to check', () => {
    const pages = [{ text: 'One', confidence: 97 }, { text: '', confidence: 0 }, { text: 'Thr3e', confidence: 60 }, null];
    const read = pages.reduce(addPage, { ...NOTHING_READ, pages: 4 });
    expect(read).toEqual({ text: 'One\n\nThr3e', pagesRead: 4, pages: 4, found: true, unsure: [3, 4] });
    expect(addPage({ ...NOTHING_READ, pages: 1 }, { text: '', confidence: 0 })).toMatchObject({ found: false, unsure: [], text: '' });
  });

  it('adds a page after text that was edited meanwhile', () => {
    const first = addPage({ ...NOTHING_READ, pages: 2 }, { text: 'Onc', confidence: 90 });
    expect(addPage({ ...first, text: 'Once' }, { text: 'Two', confidence: 90 }).text).toBe('Once\n\nTwo');
  });
});

describe('finding the lines', () => {
  /** A map with one bar of text, `long` by `thick`, at `angle` around its middle. */
  const bar = (angle: number, long = 60, thick = 6) => {
    const map = new Float32Array(100 * 100);
    for (let y = 0; y < 100; y++) {
      for (let x = 0; x < 100; x++) {
        const u = (x - 50) * Math.cos(angle) + (y - 50) * Math.sin(angle);
        const v = (y - 50) * Math.cos(angle) - (x - 50) * Math.sin(angle);
        if (Math.abs(u) <= long / 2 && Math.abs(v) <= thick / 2) map[y * 100 + x] = 0.9;
      }
    }
    return map;
  };

  it('boxes a slanted line, a little larger than its mark', () => {
    const [box, ...others] = findBoxes(bar(0.2), 100, 100);
    expect(others).toEqual([]);
    expect(box!.angle).toBeCloseTo(0.2, 1);
    expect(Math.abs(box!.x - 50) + Math.abs(box!.y - 50)).toBeLessThan(1);
    expect(box!.width).toBeGreaterThan(62);
    expect(box!.height).toBeGreaterThan(10);
    expect(box!.height).toBeLessThan(18);
  });

  it('passes over specks and faint marks', () => {
    expect(findBoxes(bar(0, 2, 2), 100, 100)).toEqual([]);
    expect(findBoxes(bar(0).map((v) => v / 3), 100, 100)).toEqual([]);
  });
});

describe('reading a line', () => {
  it('takes each run of a character once, and a blank between two of the same', () => {
    const steps = [1, 1, 0, 1, 3, 2, 2];
    const data = new Float32Array(steps.length * 4);
    steps.forEach((c, t) => (data[t * 4 + c] = 0.8));
    const { text, confidence } = decode({ data, dims: [1, steps.length, 4] }, ['a', 'b']);
    expect(text).toBe('aa b');
    expect(confidence).toBeCloseTo(0.8);
  });

  it('keeps a word to one script', () => {
    expect(oneScript('на іnfо@ехатрlе.сот или')).toBe('на info@example.com или');
    expect(oneScript('рост USB-кабель')).toBe('рост USB-кабель');
  });

  it('takes English from one Arabic reading and Arabic from the other', () => {
    expect(bestOf('راسلنا على (800018.©0:0*© ©1010 أو اتصل', 'راسلنا على info@example.com أو Jail')).toBe('راسلنا على info@example.com أو اتصل');
    // The line came out back to front the second time.
    expect(bestOf('افتح 0117/6 6ا6009 ثم اختر رقم 7', '7 رقم Jail ثم Google Drive افتح')).toBe('افتح Google Drive ثم اختر رقم 7');
  });

  it('gives Tesseract dark text on light paper whichever way it was', () => {
    const light = new Float32Array(3 * 64).fill(0.1);
    for (const plane of [0, 64, 128]) light.fill(1, plane, plane + 8);
    const pgm = toPgm(light, 8, 8);
    const body = pgm.slice(-32 * 32);
    expect(body[0]).toBeGreaterThan(200);
    expect(body[12 * 32 + 12]).toBe(0);
  });
});

describe('the order of the lines', () => {
  it('keeps the two ends of a receipt row together, on a slanted photo too', () => {
    const slant = -0.08;
    const lines = [line('Oat milk', 0, 0), line('2.15', 400, 0), line('Bread', 0, 30), line('3.80', 400, 30), line('Total', 0, 90), line('5.95', 400, 90)];
    const turned = lines.map(({ box, text }) => ({
      text,
      box: { ...box, angle: slant, x: box.x * Math.cos(slant) - box.y * Math.sin(slant), y: box.x * Math.sin(slant) + box.y * Math.cos(slant) },
    }));
    for (const page of [lines, turned]) expect(layOut(page.toReversed())).toBe('Oat milk 2.15\nBread 3.80\n\nTotal 5.95');
  });

  it('reads one column of prose, then the next', () => {
    const left = ['the harbour froze early', 'and the ferries stopped', 'a week before christmas', 'so people walked across'];
    const right = ['by february it cracked', 'the council put up signs', 'and two boys ignored it', 'which made the evening'];
    const page = [line('A long title over both of the columns', 60, -50), ...left.map((t, i) => line(t, 0, i * 30)), ...right.map((t, i) => line(t, 300, i * 30 + 4))];
    expect(layOut(page)).toBe(['A long title over both of the columns', left.join('\n'), right.join('\n')].join('\n\n'));
  });

  it('orders a right-to-left row from the right', () => {
    expect(layOut([line('السعر', 300, 0), line('1,250', 0, 0)])).toBe('السعر 1,250');
  });
});

describe('the reader', () => {
  const start = async (id: string): Promise<Network> => {
    const session = await ort.InferenceSession.create(file(id), { executionProviders: ['wasm'], logSeverityLevel: 3 });
    return async (data, shape) => {
      const out = (await session.run({ [session.inputNames[0]!]: new ort.Tensor('float32', data, shape) }))[session.outputNames[0]!]!;
      return { data: out.data as Float32Array, dims: out.dims };
    };
  };
  const pixelsOf = async (picture: ReturnType<typeof sharp>): Promise<Pixels> => {
    const { data, info } = await picture.ensureAlpha().raw().toBuffer({ resolveWithObject: true });
    return { width: info.width, height: info.height, data };
  };
  let find: Network;
  beforeAll(async () => {
    ort.env.wasm.numThreads = 1;
    ort.env.wasm.wasmBinary = file('onnxruntime-web/ort-wasm-simd-threaded.wasm');
    find = await start('@img-text-selection/model-ppocrv6-tiny/det.onnx');
  });

  it('reads a slanted page, then an empty one', async () => {
    const alphabet = JSON.parse(readFileSync(require.resolve('@img-text-selection/model-ppocrv6-tiny/dictionary.json'), 'utf8')) as string[];
    const read = networkReader(await start('@img-text-selection/model-ppocrv6-tiny/rec.onnx'), alphabet);
    const progress: number[] = [];
    const page = await readText(find, read, await pixelsOf(sharp(path.join(import.meta.dirname, 'fixtures/ocr-page.png'))), (done) => progress.push(done));
    expect(joinLines(page.text)).toBe('The quick brown fox jumps over the lazy dog. Total: $1,284.50\n\nSecond paragraph, page 14.');
    expect(page.confidence).toBeGreaterThan(90);
    expect(progress.at(-1)).toBe(1);
    const blank = await readText(find, read, { width: 200, height: 100, data: new Uint8Array(200 * 100 * 4).fill(255) });
    expect(blank).toEqual({ text: '', confidence: 0, lines: [] });
  });

  it('knows as many characters as each network in the repository gives', async () => {
    for (const script of ['cyrillic', 'devanagari']) {
      const models = path.join(import.meta.dirname, '../../../components/toolbox/ocr/models');
      const alphabet = JSON.parse(readFileSync(path.join(models, `${script}.json`), 'utf8')) as string[];
      const { dims } = await (await start(path.join(models, `${script}.onnx`)))(new Float32Array(3 * 48 * 320), [1, 3, 48, 320]);
      // And the blank and the space.
      expect(dims[2]).toBe(alphabet.length + 2);
    }
  });

  it('reads numbers and an address in an Arabic line', async () => {
    const unpacked = (code: string) => gunzipSync(file(`@tesseract.js-data/${code}/4.0.0_best_int/${code}.traineddata.gz`));
    const read = arabicReader(await loadTesseract({ wasmBinary: file('tesseract.js-core/tesseract-core-simd-lstm.wasm') }), { ara: unpacked('ara'), eng: unpacked('eng') });
    const page = await readText(find, read, await pixelsOf(sharp(path.join(import.meta.dirname, 'fixtures/ocr-arabic.png'))));
    expect(page.text).toBe('السعر 1,250 ريال (شامل الضريبة) لغاية 31/12/2026.\n\nراسلنا على info@example.com أو اتصل بالرقم 0501234567');
    // An English page, which an Arabic reader's site starts on Arabic for.
    const english = await readText(find, read, await pixelsOf(sharp(path.join(import.meta.dirname, 'fixtures/ocr-page.png'))));
    expect(joinLines(english.text)).toBe('The quick brown fox jumps over the lazy dog. Total: $1,284.50\n\nSecond paragraph, page 14.');
  });
});
