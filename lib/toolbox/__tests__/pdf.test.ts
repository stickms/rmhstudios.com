import { decodePDFRawStream, PDFDocument, PDFRawStream, rgb, type PDFPage } from '@cantoo/pdf-lib';
import { describe, expect, it } from 'vitest';
import type { EraseItem, TextItem } from '@/lib/toolbox/pdf/edits';
import { cornersOf } from '@/lib/toolbox/pdf/geometry';
import { fillWithPaper, findInk, type Raster } from '@/lib/toolbox/pdf/paper';
import { fromShown } from '@/lib/toolbox/pdf/place';
import { openForTest, openPdfjs, PIXEL, replacing, textOf } from './pdf-harness';

async function make(...pages: ((page: PDFPage, doc: PDFDocument) => Promise<void> | void)[]): Promise<Uint8Array> {
  const doc = await PDFDocument.create();
  for (const draw of pages) await draw(doc.addPage([400, 300]), doc);
  return doc.save();
}

const letter = (page: PDFPage) => {
  page.drawText('Dear Jordan Ellis,', { x: 40, y: 240, size: 14 });
  page.drawText('Your account is 5512-8841 today.', { x: 40, y: 210, size: 12, color: rgb(0.8, 0, 0) });
};

/** Every stream of a file, unpacked, so a word that is hidden and not gone is found. */
async function everythingIn(bytes: Uint8Array): Promise<string> {
  const doc = await PDFDocument.load(bytes);
  return doc.context.enumerateIndirectObjects().map(([, o]) => {
    if (!(o instanceof PDFRawStream)) return o.toString();
    try {
      return `${o.dict.toString()} ${Buffer.from(decodePDFRawStream(o).decode()).toString('latin1')}`;
    } catch {
      return o.dict.toString();
    }
  }).join('\n');
}
/** pdf-lib writes text as the hex of its letters. */
const hexOf = (text: string) => Buffer.from(text, 'latin1').toString('hex').toUpperCase();
const holds = (all: string, text: string) => all.toUpperCase().includes(hexOf(text)) || all.includes(text);

const erase = (x: number, y: number, width: number, height: number, black = false): EraseItem => ({ id: 'e', kind: 'erase', x, y, width, height, angle: 0, black, paper: '#ffffff' });
const added = (text: string, more: Partial<TextItem> = {}): TextItem => ({
  id: 'n', kind: 'text', text, x: 40, y: 150, angle: 0, size: 12, family: 'sans', bold: false, italic: false, color: '#000000', own: null, stretch: 1, tracking: 0, wordGap: null, rtl: false, ...more,
});

describe('text of a PDF', () => {
  it('is found where it is, in its size and colour', async () => {
    const { lines } = await openForTest(await make(letter));
    expect(lines.map((l) => l.text)).toEqual(['Dear Jordan Ellis,', 'Your account is 5512-8841 today.']);
    expect(lines[1]).toMatchObject({ x: 40, y: 90, size: 12, color: '#cc0000' });
  });

  it('is replaced, and the old words leave the file', async () => {
    const { lines, save } = await openForTest(await make(letter));
    const out = await save([replacing(lines[1]!, 'Your account is closed.')]);
    expect(await textOf(out)).toContain('Your account is closed.');
    const all = await everythingIn(out);
    expect(holds(all, 'Jordan')).toBe(true);
    expect(holds(all, '8841')).toBe(false);
  });

  it('can be added in any script', async () => {
    const { save } = await openForTest(await make(letter));
    expect(await textOf(await save([added('Привет, größer')]))).toContain('Привет, größer');
  });
});

describe('an erased area', () => {
  it.each([false, true])('takes its letters out of the file and leaves the rest (black: %s)', async (black) => {
    const { save } = await openForTest(await make(letter));
    // The account number alone: 12 point Helvetica, after "Your account is ".
    const out = await save([erase(122, 80, 60, 14, black)]);
    expect(await textOf(out)).toMatch(/Your account is\s+today\./);
    expect(holds(await everythingIn(out), '8841')).toBe(false);
  });

  it.each([false, true])('is not saved while the picture under it is still in the file (black: %s)', async (black) => {
    const photo = async (page: PDFPage, doc: PDFDocument) => page.drawImage(await doc.embedPng(PIXEL), { x: 40, y: 40, width: 200, height: 100 });
    const { save, marks } = await openForTest(await make(photo));
    expect(marks.pictures).toHaveLength(1);
    // Its middle, where nothing can rewrite it here; the same for a scanned line that was changed; and a place beside it.
    await expect(save([erase(100, 180, 40, 40, black)])).rejects.toThrow('picture');
    const corners = [{ x: 100, y: 180 }, { x: 140, y: 180 }, { x: 140, y: 200 }, { x: 100, y: 200 }];
    await expect(save([added('New', { replaces: { glyphs: [], areas: [corners] } })])).rejects.toThrow('picture');
    await expect(save([erase(300, 180, 40, 40, black)])).resolves.toBeInstanceOf(Uint8Array);
  });

  it('tells which pages have a line that runs through it', async () => {
    const { save } = await openForTest(await make((page) => page.drawLine({ start: { x: 40, y: 100 }, end: { x: 300, y: 100 } })));
    const covered: number[] = [];
    const onCovered = (page: number) => covered.push(page);
    await save([erase(300, 20, 40, 40, true)], { onCovered });
    expect(covered).toEqual([]);
    await save([erase(100, 180, 40, 40, true)], { onCovered });
    expect(covered).toEqual([1]);
  });
});

describe('pages', () => {
  const three = () => make(...['One', 'Two', 'Three'].map((word) => (page: PDFPage) => page.drawText(word, { x: 40, y: 200 })));

  it('are saved in their new order, without the deleted ones', async () => {
    const { pages, save } = await openForTest(await three());
    const out = await save([], { pages: [{ ...pages[2]!, turn: 90 }, pages[0]!] });
    const doc = await openPdfjs(out);
    expect(doc.numPages).toBe(2);
    expect([await textOf(out, 0), await textOf(out, 1)]).toEqual(['Three', 'One']);
    expect((await doc.getPage(1)).rotate).toBe(90);
    expect(holds(await everythingIn(out), 'Two')).toBe(false);
  });
});

describe('a form', () => {
  it('keeps what was filled in', async () => {
    const bytes = await make((page, doc) => {
      const form = doc.getForm();
      form.createTextField('name').addToPage(page, { x: 40, y: 200, width: 200, height: 20 });
      form.createCheckBox('agree').addToPage(page, { x: 40, y: 170, width: 14, height: 14 });
    });
    const { save } = await openForTest(bytes);
    const form = (await PDFDocument.load(await save([], { fields: { name: 'Zoë', agree: true } }))).getForm();
    expect(form.getTextField('name').getText()).toBe('Zoë');
    expect(form.getCheckBox('agree').isChecked()).toBe(true);
  });
});

describe('a locked file', () => {
  it('is saved with the same password', async () => {
    const { save } = await openForTest(await make(letter));
    const out = await save([added('Kept')], { password: 'open sesame' });
    await expect(openPdfjs(out)).rejects.toThrow();
    expect(await textOf(out, 0, 'open sesame')).toContain('Kept');
    // Printing and copying stay allowed.
    const may = await (await openPdfjs(out, 'open sesame')).getPermissions();
    expect(may).toContain(0x04);
    expect(may).toContain(0x10);
  });

  it('that only its owner may change still opens without a password, with its limits', async () => {
    const { save } = await openForTest(await make(letter));
    const out = await save([added('Kept')], { password: 'owner', opensFreely: true, allowed: new Set([0x04]) });
    expect(await textOf(out)).toContain('Kept');
    const may = await (await openPdfjs(out)).getPermissions();
    expect(may).toContain(0x04);
    expect(may).not.toContain(0x08);
    expect(may).not.toContain(0x10);
  });
});

describe('a turned page', () => {
  it('takes a place on the screen back to the page', () => {
    const size = { width: 400, height: 300 };
    expect(fromShown({ x: 10, y: 20 }, 0, size)).toEqual({ x: 10, y: 20 });
    expect(fromShown({ x: 0, y: 0 }, 90, size)).toEqual({ x: 0, y: 300 });
    expect(fromShown({ x: 0, y: 0 }, 180, size)).toEqual({ x: 400, y: 300 });
    expect(fromShown({ x: 0, y: 0 }, 270, size)).toEqual({ x: 400, y: 0 });
  });
});

describe('a scan', () => {
  it('can be searched once its words are read, and only those are hidden', async () => {
    const { save } = await openForTest(await make(() => {}));
    const words = [{ text: 'Harbour', x: 40, y: 100, angle: 0, size: 12, width: 50 }];
    const { lines } = await openForTest(await save([added('Street')], { words }));
    expect(Object.fromEntries(lines.map((l) => [l.text, l.hidden]))).toEqual({ Harbour: true, Street: false });
  });

  /** Paper that darkens to the right, with a bar of ink on it. */
  const scan = (): Raster => {
    const [width, height] = [200, 80];
    const data = new Uint8ClampedArray(width * height * 4);
    for (let y = 0; y < height; y++) for (let x = 0; x < width; x++) {
      const inked = x >= 60 && x < 140 && y >= 30 && y < 50 && x % 8 < 4;
      const v = inked ? 30 : 250 - x / 4;
      data.set([v, v, v, 255], (y * width + x) * 4);
    }
    return { width, height, data };
  };

  it('has its ink found', () => {
    const ink = findInk(scan())!;
    expect(ink.left).toBeGreaterThanOrEqual(58);
    expect(ink.right).toBeLessThanOrEqual(142);
    expect(parseInt(ink.color.slice(1, 3), 16)).toBeLessThan(60);
  });

  it('gets its own paper where the ink was, shading included', () => {
    const raster = scan();
    fillWithPaper(raster, cornersOf({ x: 55, y: 25, width: 90, height: 30 }, 0));
    for (const x of [62, 100, 137]) expect(Math.abs(raster.data[(40 * 200 + x) * 4]! - (250 - x / 4))).toBeLessThan(6);
  });
});
