/** What a person has done to a PDF: its pages in their new order, what was put on each, and what was filled in. */
import type { Point, Rect } from './geometry';
import type { Family } from './lines';

/** Places are in points from the top left of the page as the file has it (`Frame` in `lines.ts`), before it is turned. */
interface Placed {
  id: string;
}

export interface TextItem extends Placed {
  kind: 'text';
  text: string;
  /** Where its first line starts, on the baseline; for text read from the right, its right end. */
  x: number;
  y: number;
  /** Clockwise. */
  angle: number;
  size: number;
  family: Family;
  bold: boolean;
  italic: boolean;
  color: string;
  /** A font of the file's own, by name, for the letters it has. Null once another is chosen. */
  own: string | null;
  stretch: number;
  tracking: number;
  /** The space between words in ems, or null for the font's. */
  wordGap: number | null;
  rtl: boolean;
  /** What it stands in for: letters of the page by number, or a part of a picture. */
  replaces?: { glyphs: readonly number[]; areas: readonly (readonly Point[])[] };
  /** The line of the page it stands in for, by its key in the editor. */
  line?: string;
  /** The pieces after it on its line, which move when it gets longer. */
  tail?: readonly string[];
}

export interface PictureItem extends Placed, Rect {
  kind: 'picture';
  angle: number;
  /** Key of its bytes in the session. */
  source: string;
}

export interface InkItem extends Placed {
  kind: 'ink';
  shape: 'pen' | 'marker' | 'line' | 'box';
  strokes: readonly (readonly Point[])[];
  color: string;
  width: number;
}

export interface EraseItem extends Placed, Rect {
  kind: 'erase';
  angle: number;
  /** Black out, or null to leave the paper. */
  black: boolean;
  /** The page's colour there. */
  paper: string;
}

export type Item = TextItem | PictureItem | InkItem | EraseItem;

export interface EditedPage {
  id: string;
  /** The file it came from, and its index there. */
  source: string;
  index: number;
  /** Added to the turn the file gives it. */
  turn: 0 | 90 | 180 | 270;
  items: readonly Item[];
}

export type FieldValue = string | boolean | readonly string[];

export interface Edits {
  pages: readonly EditedPage[];
  /** Form fields of the first file, by name. */
  fields: Readonly<Record<string, FieldValue>>;
}

export const NO_EDITS: Edits = { pages: [], fields: {} };

/** How far apart lines of added text are, in ems. */
export const LEADING = 1.2;

export const turned = (turn: EditedPage['turn'], by: 90 | -90): EditedPage['turn'] => (((turn + by + 360) % 360) as EditedPage['turn']);

export const withPage = (edits: Edits, id: string, change: (page: EditedPage) => EditedPage): Edits => ({ ...edits, pages: edits.pages.map((p) => (p.id === id ? change(p) : p)) });

/** The page with `item` on it, in the place of the one with its id if there is one. */
export const withItem = (page: EditedPage, item: Item): EditedPage => ({
  ...page,
  items: page.items.some((i) => i.id === item.id) ? page.items.map((i) => (i.id === item.id ? item : i)) : [...page.items, item],
});

export const withoutItem = (page: EditedPage, id: string): EditedPage => ({ ...page, items: page.items.filter((i) => i.id !== id) });

/** `item` moved on its page. */
export function moved(item: Item, dx: number, dy: number): Item {
  if (item.kind === 'ink') return { ...item, strokes: item.strokes.map((s) => s.map((p) => ({ x: p.x + dx, y: p.y + dy }))) };
  return { ...item, x: item.x + dx, y: item.y + dy };
}

/** Undo and redo, by whole states: each shares everything it did not change with the one before. */
export interface History<T> {
  past: readonly T[];
  now: T;
  next: readonly T[];
}

const MOST_STEPS = 200;

export const begin = <T>(now: T): History<T> => ({ past: [], now, next: [] });
export const step = <T>(h: History<T>, now: T): History<T> => (now === h.now ? h : { past: [...h.past, h.now].slice(-MOST_STEPS), now, next: [] });
export const undo = <T>(h: History<T>): History<T> => (h.past.length ? { past: h.past.slice(0, -1), now: h.past.at(-1)!, next: [h.now, ...h.next] } : h);
export const redo = <T>(h: History<T>): History<T> => (h.next.length ? { past: [...h.past, h.now], now: h.next[0]!, next: h.next.slice(1) } : h);
