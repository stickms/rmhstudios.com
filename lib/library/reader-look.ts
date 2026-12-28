/**
 * RMH Studios — Library, how a book looks in the reader: its page and text colours, its type, and what surrounds it.
 *
 * One look per kind of book, kept on the device. An EPUB takes all of it. A PDF is a picture of a printed page, so it
 * takes the colours (`inkPixel`, and the same sum in the page shader of `BookCanvas`), and its type settings apply where
 * its text is set again, in the text view.
 *
 * Pure apart from reading and writing the one key.
 */

import {
  contrastRatio,
  parseHex,
  readableForeground,
  relativeLuminance,
  toHex,
  type RGB,
} from '@/lib/appearance/contrast';
import { TEXT_FONT_IDS, type TextFontId } from '@/lib/appearance/fonts';
import { clamp } from '@/lib/core/math';
import { persisted, readString } from '@/lib/core/persist';

export type BookKind = 'epub' | 'pdf';

export interface PaperColors {
  page: string;
  text: string;
}

/**
 * The ready-made themes, lightest first. Every pair is at least 7:1, checked by a test, except where a book brings its
 * own colours (`original`). The set follows the ones readers know from writing and reading apps: white, sepia, a green,
 * a dark and a black, and between them a cream, a rose, a mist, a dusk and a forest.
 */
export const READER_THEMES = {
  original: { page: '#ffffff', text: '#1a1a1a' },
  cream: { page: '#fbf5e6', text: '#2f2a22' },
  sepia: { page: '#f4ecd8', text: '#3a2f23' },
  nature: { page: '#dfe9d8', text: '#20301f' },
  rose: { page: '#f8e7e4', text: '#3b2526' },
  mist: { page: '#e4eaf0', text: '#1f2b37' },
  dusk: { page: '#363a43', text: '#eceae4' },
  forest: { page: '#14201b', text: '#cfdcd0' },
  dark: { page: '#15151a', text: '#d7d7db' },
  black: { page: '#000000', text: '#c9c9c9' },
} as const satisfies Record<string, PaperColors>;

export type ReaderThemeId = keyof typeof READER_THEMES;
export const READER_THEME_IDS = Object.keys(READER_THEMES) as ReaderThemeId[];

/** What is behind the book: the site's theme, the page's colour, the pages' average, the pages blurred, or a colour. */
export const AROUNDS = ['site', 'page', 'average', 'blur', 'custom'] as const;
export type Around = (typeof AROUNDS)[number];

/** Line spacings on offer; 0 leaves the book's own. */
export const LINES = [0, 1.4, 1.6, 1.8] as const;
export type Line = (typeof LINES)[number];

/** Text size, as a multiple of the book's own. */
export const SIZE = { min: 0.7, max: 1.8, step: 0.1 } as const;

export interface ReaderLook {
  theme: ReaderThemeId | 'custom';
  /** The reader's own colours, used when `theme` is `custom`. */
  page: string;
  text: string;
  /** `book` leaves the faces the book asks for. */
  font: TextFontId | 'book';
  size: number;
  line: Line;
  around: Around;
  aroundColor: string;
}

const base: ReaderLook = {
  theme: 'original',
  page: '#fbf5e6',
  text: '#2f2a22',
  font: 'book',
  size: 1,
  line: 0,
  around: 'site',
  aroundColor: '#2b2f36',
};
/** An EPUB has opened dark since the reader had themes, and a PDF as it was printed. */
export const DEFAULT_LOOKS: Record<BookKind, ReaderLook> = { epub: { ...base, theme: 'dark' }, pdf: base };

const HEX = /^#[0-9a-f]{6}$/i;
const oneOf = <T>(list: readonly T[], value: unknown, fallback: T): T =>
  list.includes(value as T) ? (value as T) : fallback;

/** A look from untrusted parts: anything that is not a valid value is the default's. */
export function normalizeLook(raw: unknown, kind: BookKind): ReaderLook {
  const from = (typeof raw === 'object' && raw !== null ? raw : {}) as Partial<Record<keyof ReaderLook, unknown>>;
  const fallback = DEFAULT_LOOKS[kind];
  const hex = (value: unknown, or: string) => (typeof value === 'string' && HEX.test(value) ? value.toLowerCase() : or);
  const size = Number(from.size);
  return {
    theme: oneOf([...READER_THEME_IDS, 'custom' as const], from.theme, fallback.theme),
    page: hex(from.page, fallback.page),
    text: hex(from.text, fallback.text),
    font: oneOf(['book' as const, ...TEXT_FONT_IDS], from.font, fallback.font),
    size: Number.isFinite(size) && size > 0 ? clamp(Math.round(size * 10) / 10, SIZE.min, SIZE.max) : fallback.size,
    line: oneOf(LINES, from.line, fallback.line),
    around: oneOf(AROUNDS, from.around, fallback.around),
    aroundColor: hex(from.aroundColor, fallback.aroundColor),
  };
}

const LOOK_KEY = 'rmh-reader-look';
/** The EPUB theme before 2026-12-28: `light`, `sepia` or `dark`. */
const OLD_THEME_KEY = 'rmh-epub-theme';
const store = persisted<Partial<Record<BookKind, unknown>>>({ key: LOOK_KEY, fallback: {} });

export function readLook(kind: BookKind): ReaderLook {
  const saved = store.read()?.[kind];
  if (saved === undefined && kind === 'epub') {
    const old = readString(OLD_THEME_KEY);
    return normalizeLook({ theme: old === 'light' ? 'original' : old }, kind);
  }
  return normalizeLook(saved, kind);
}

export function writeLook(kind: BookKind, look: ReaderLook): void {
  store.write({ ...store.read(), [kind]: look });
}

export function lookColors(look: ReaderLook): PaperColors {
  return look.theme === 'custom' ? { page: look.page, text: look.text } : READER_THEMES[look.theme];
}

/** A text colour that reads on `page`, for a reader who has chosen only the page. */
export function textFor(page: string): string {
  const soft = readableForeground(page) === '#ffffff' ? '#ececec' : '#1a1a1a';
  return contrastRatio(soft, page) >= 4.5 ? soft : inkOn(page);
}

/* ─── Colour sums ──────────────────────────────────────────────────────────────────────────────────────────────── */

export function mix(a: string, b: string, t: number): string {
  const from = parseHex(a);
  const to = parseHex(b);
  const at = (k: keyof RGB) => from[k] + (to[k] - from[k]) * t;
  return toHex({ r: at('r'), g: at('g'), b: at('b') });
}

/** Ink for a ground of any colour: soft black or white, or full black where the ground is mid-grey. 4.5:1 always. */
export function inkOn(ground: string): string {
  const ink = readableForeground(ground);
  if (contrastRatio(ink, ground) >= 4.5) return ink;
  return contrastRatio('#000000', ground) > contrastRatio('#ffffff', ground) ? '#000000' : '#ffffff';
}

const firstOf = (choices: readonly string[], grounds: readonly string[], ratio: number, or: string): string =>
  choices.find((choice) => grounds.every((ground) => contrastRatio(choice, ground) >= ratio)) ?? or;

/** The site's colour tokens. */
type Token = `--site-${string}`;

/**
 * The site's tokens on a ground of one colour, so the reader's bar, menus and scrubber read on it. The other grounds
 * move towards the ink while there is contrast to spare, and away from it when there is not.
 */
export function groundTokens(ground: string, ink = inkOn(ground)): Record<Token, string> {
  const away = ink === '#ffffff' || relativeLuminance(ink) > 0.4 ? '#000000' : '#ffffff';
  const shade = (amount: number) => {
    const near = mix(ground, ink, amount);
    return contrastRatio(near, ink) >= 7 ? near : mix(ground, away, amount * 1.6);
  };
  const subtle = shade(0.09);
  const surface = shade(0.04);
  const grounds = [ground, surface, subtle];
  const softer = (amounts: readonly number[]) => amounts.map((t) => mix(ink, ground, t));
  return {
    '--site-bg': ground,
    '--site-surface': surface,
    '--site-bg-subtle': subtle,
    '--site-surface-hover': subtle,
    '--site-border': mix(ground, ink, 0.24),
    '--site-edge': firstOf(softer([0.5, 0.4, 0.3, 0.2, 0.1]), grounds, 3, ink),
    '--site-text': ink,
    '--site-text-muted': firstOf(softer([0.38, 0.28, 0.18, 0.08]), grounds, 4.5, ink),
    '--site-accent': ink,
    '--site-accent-fg': ground,
    '--site-danger': firstOf(['#c40016', '#ff8d90', '#ffc9ca', '#7a000e'], grounds, 4.5, ink),
  };
}

/** How much of a coloured pixel's own colour stays when a page is re-inked. */
export const INK_KEEP = 0.85;

/**
 * One pixel of a black-on-white page in other colours: its lightness runs from the text colour to the page colour, and
 * what colour it had stays on top. The page shader in `BookCanvas` does the same sum.
 */
export function inkPixel({ r, g, b }: RGB, { page, text }: PaperColors): RGB {
  const light = (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255;
  const from = parseHex(text);
  const to = parseHex(page);
  const at = (k: keyof RGB, own: number) =>
    clamp(from[k] + (to[k] - from[k]) * light + (own - light * 255) * INK_KEEP, 0, 255);
  return { r: at('r', r), g: at('g', g), b: at('b', b) };
}
