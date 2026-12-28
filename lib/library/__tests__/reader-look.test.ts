import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { contrastRatio, parseHex, toHex } from '@/lib/appearance/contrast';
import {
  DEFAULT_LOOKS,
  groundTokens,
  inkOn,
  inkPixel,
  normalizeLook,
  readLook,
  READER_THEME_IDS,
  READER_THEMES,
  textFor,
  writeLook,
} from '@/lib/library/reader-look';
import { averageColor, blurredBackdrop, inkPixels, pictureBoxes, type Pixels } from '@/lib/library/page-ambience';
import { bookCss, facesFor, type BookLook } from '@/lib/library/book-style';

/** Colours from every corner of the cube, mid-greys included. */
const GROUNDS = ['00', '33', '66', '77', '80', '99', 'cc', 'ff'].flatMap((r) =>
  ['00', '55', '77', 'aa', 'ff'].flatMap((g) => ['00', '55', '77', 'aa', 'ff'].map((b) => `#${r}${g}${b}`)),
);

describe('the reader themes', () => {
  it.each(READER_THEME_IDS)('%s reads easily', (id) => {
    const { page, text } = READER_THEMES[id];
    expect(contrastRatio(page, text)).toBeGreaterThanOrEqual(7);
  });

  it('gives any page colour a text colour that reads on it', () => {
    for (const page of GROUNDS) expect(contrastRatio(textFor(page), page), page).toBeGreaterThanOrEqual(4.5);
  });
});

describe('controls on a ground of any colour', () => {
  it('keep text at 4.5:1 and outlines at 3:1 on every surface', () => {
    for (const ground of [...GROUNDS, ...READER_THEME_IDS.map((id) => READER_THEMES[id].page)]) {
      const t = groundTokens(ground);
      for (const under of [t['--site-bg'], t['--site-surface'], t['--site-bg-subtle']]) {
        for (const ink of ['--site-text', '--site-text-muted', '--site-danger'] as const) {
          expect(contrastRatio(t[ink], under), `${ink} on ${under}, ground ${ground}`).toBeGreaterThanOrEqual(4.5);
        }
        expect(contrastRatio(t['--site-edge'], under), `edge on ${under}`).toBeGreaterThanOrEqual(3);
      }
    }
  });
});

describe('the saved look', () => {
  beforeEach(() => {
    const kept = new Map<string, string>();
    vi.stubGlobal('localStorage', {
      getItem: (key: string) => kept.get(key) ?? null,
      setItem: (key: string, value: string) => kept.set(key, value),
      removeItem: (key: string) => kept.delete(key),
    });
  });
  afterEach(() => vi.unstubAllGlobals());

  it('is each kind of book’s own', () => {
    writeLook('epub', { ...DEFAULT_LOOKS.epub, theme: 'sepia', font: 'literata', size: 1.2 });
    expect(readLook('epub')).toMatchObject({ theme: 'sepia', font: 'literata', size: 1.2 });
    expect(readLook('pdf')).toEqual(DEFAULT_LOOKS.pdf);
  });

  it.each([
    ['light', 'original'],
    ['sepia', 'sepia'],
    ['dark', 'dark'],
    ['pink', 'dark'],
  ])('takes over the EPUB theme saved before (%s)', (old, theme) => {
    localStorage.setItem('rmh-epub-theme', old);
    expect(readLook('epub').theme).toBe(theme);
    expect(readLook('pdf').theme).toBe('original');
  });

  it('puts the default in place of anything that is not a choice', () => {
    const junk = {
      theme: 'x',
      page: 'red; }',
      text: 7,
      font: 'Comic Sans',
      size: 99,
      line: 3,
      around: [],
      aroundColor: '',
    };
    expect(normalizeLook(junk, 'pdf')).toEqual({ ...DEFAULT_LOOKS.pdf, size: 1.8 });
    expect(normalizeLook(null, 'epub')).toEqual(DEFAULT_LOOKS.epub);
  });
});

const solid = (hex: string, width = 4, height = 4): Pixels => {
  const { r, g, b } = parseHex(hex);
  return {
    width,
    height,
    data: new Uint8ClampedArray(Array.from({ length: width * height }, () => [r, g, b, 255]).flat()),
  };
};

describe('re-inking a printed page', () => {
  it('turns paper into the page colour and ink into the text colour', () => {
    const { page, text } = READER_THEMES.dark;
    expect(toHex(inkPixel(parseHex('#ffffff'), READER_THEMES.dark))).toBe(page);
    expect(toHex(inkPixel(parseHex('#000000'), READER_THEMES.dark))).toBe(text);
  });

  it('leaves a picture its colours on a dark page', () => {
    const pixels = solid('#c03020');
    inkPixels(pixels, READER_THEMES.black, [[0, 0, 0.5, 1]]);
    expect([...pixels.data.slice(0, 3)]).toEqual([0xc0, 0x30, 0x20]);
    expect([...pixels.data.slice(8, 11)]).not.toEqual([0xc0, 0x30, 0x20]);
  });
});

describe('the pictures on a PDF page', () => {
  /** Bottom left, top left, bottom right, as pdf.js reports them. */
  const corners = (l: number, t: number, r: number, b: number) => [l, b, l, t, r, b];

  it('finds them, and leaves out ornaments', () => {
    expect(pictureBoxes([...corners(0.125, 0.25, 0.5, 0.5), ...corners(0.9, 0.9, 0.92, 0.92)])).toEqual([
      [0.125, 0.25, 0.5, 0.5],
    ]);
  });

  it('takes a scanned page, in one piece or in strips, for a page', () => {
    expect(pictureBoxes(corners(0, 0, 1, 1))).toEqual([]);
    expect(pictureBoxes([0, 0.25, 0.5, 0.75].flatMap((y) => corners(0, y, 1, y + 0.25)))).toEqual([]);
    expect(pictureBoxes(null)).toEqual([]);
  });
});

describe('surroundings taken from the pages', () => {
  it('average the pages on show', () => {
    expect(averageColor([solid('#000000'), solid('#ffffff')])).toBe('#808080');
    expect(averageColor([])).toBeNull();
  });

  it('are blurred without a spot the controls cannot be read on', () => {
    const pages = [solid('#000000'), solid('#ffffff')];
    const average = averageColor(pages)!;
    const { data } = blurredBackdrop(pages, average);
    for (let i = 0; i < data.length; i += 4) {
      const spot = toHex({ r: data[i]!, g: data[i + 1]!, b: data[i + 2]! });
      expect(contrastRatio(spot, inkOn(average)), spot).toBeGreaterThanOrEqual(4.4);
    }
  });
});

describe('the style written into an EPUB', () => {
  const look: BookLook = { ...READER_THEMES.dark, bookColors: false, font: 'literata', size: 1, line: 1.6 };

  it('can stand inside XML', () => {
    expect(bookCss(look, `'Literata', serif`)).not.toMatch(/[<>&]/);
  });

  it('leaves the colours of a book on its own white page', () => {
    expect(bookCss({ ...look, ...READER_THEMES.original, bookColors: true })).not.toContain('body *');
    expect(bookCss(look)).toContain(`color: ${look.text} !important`);
  });

  it('carries only the scripts and slants a section uses', () => {
    const face = (range: string, style = 'normal') =>
      `@font-face { font-style: ${style}; src: url('/f.woff2'); unicode-range: ${range}; }`;
    const [latin, greek, italic] = [
      face('U+0000-00FF, U+2000-206F'),
      face('U+0370-03FF'),
      face('U+0000-00FF', 'italic'),
    ];
    const sheet = [latin, greek, italic].join('\n');
    expect(facesFor(sheet, 'plain text', false)).toBe(latin);
    expect(facesFor(sheet, 'λόγος', false)).toBe(greek);
    expect(facesFor(sheet, 'plain text', true)).toBe(`${latin}\n${italic}`);
  });
});
