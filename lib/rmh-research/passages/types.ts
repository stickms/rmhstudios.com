/**
 * Key passages, stated limitations and headings found in a PDF's own text (PR3, F1). Everything here is pure and
 * client-safe: it runs in a Web Worker in the reader and in tests, never on the server, and it never calls a model.
 *
 * The one rule the whole engine keeps: a passage is a contiguous run of the page's own text. The layout pass groups
 * pdf.js items into lines and paragraphs but never reorders them, so every passage's offsets point at the words it
 * shows, and the reader can paint it where it sits.
 */

/** One pdf.js text item, reduced to what the engine reads. */
export interface PageItem {
  /** the item's text, exactly as pdf.js gives it */
  s: string;
  /** transform[4] and transform[5]: PDF space, y grows up the page */
  x: number;
  y: number;
  w: number;
  /** the line height: the item's height, or |transform[3]| when pdf.js leaves it 0 */
  h: number;
  /** pdf.js's font name, compared only for equality */
  f: string;
  /** pdf.js's hasEOL: a line ends after this item */
  eol: boolean;
}

/** What a sentence's words say about it, from the English cue lists in `cues.ts`. */
export type Cue = 'finding' | 'limitation' | 'future' | 'uncertain';

/** Offsets into `pageText(page)` and `pageText(endPage)`. The engine keeps a passage on one page, so they are equal. */
export interface QuoteAt {
  page: number;
  start: number;
  endPage: number;
  end: number;
}

export interface Passage extends QuoteAt {
  /** the sentence as read: whitespace collapsed, a line-final hyphen joined; its `quoteKey` equals the raw slice's */
  text: string;
  /** the heading it sits under, as printed, or null before the first heading */
  section: string | null;
  /** the paragraph's number in the document, from 1 */
  para: number;
  cue: Cue | null;
}

export interface FoundHeading {
  text: string;
  page: number;
  level: 1 | 2;
}

export interface PassageStats {
  pages: number;
  pagesCapped: boolean;
  sentences: number;
  eligible: number;
  /** more than CAP_ELIGIBLE eligible sentences: ranked within each section first */
  capped: boolean;
  /** the most sentences one ranking ran over: at most CAP_ELIGIBLE (`rank.ts`) */
  rankedAtOnce: number;
  /** three or more of abstract, introduction, methods, results, discussion, conclusion were found as headings */
  imrad: boolean;
  /** the text reads as English, so the cue lists apply */
  cuesApply: boolean;
  /** milliseconds, filled in by the worker; 0 from `findPassages` itself so its output is deterministic */
  ms: number;
}

export interface PassageReport {
  status: 'ok' | 'too-little-text' | 'no-text';
  /** document order, 4 to 10 */
  key: Passage[];
  /** discussion and conclusion first, then document order, at most 6 */
  limitations: Passage[];
  /** at most 200 */
  headings: FoundHeading[];
  stats: PassageStats;
}

export type PassageMode = 'passages' | 'headings';

/** Main thread to worker. Pages are posted one at a time so the reader can show "Reading page n of N". */
export type ToPassages =
  | { type: 'start'; mode: PassageMode; pages: number }
  | { type: 'page'; n: number; items: PageItem[] }
  | { type: 'end' };

/** Worker to main thread. */
export type FromPassages =
  | { type: 'progress'; phase: 'layout' | 'rank'; done: number; total: number }
  | { type: 'done'; report: PassageReport }
  | { type: 'error'; message: string };
