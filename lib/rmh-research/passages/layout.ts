/**
 * From pdf.js items to lines, paragraphs and headings. Items are grouped, never reordered: a line is a run of
 * consecutive items and a paragraph a run of consecutive lines, so every offset stays an offset into the page's own
 * text (`pageText`). What cannot be read in order is dropped, not repaired.
 */
import { pageText } from './anchor';
import type { FoundHeading, PageItem } from './types';

export type SectionKind = 'abstract' | 'introduction' | 'methods' | 'results' | 'discussion' | 'conclusion';

export interface Line {
  page: number;
  /** offsets into pageText(page) */
  start: number;
  end: number;
  /** whitespace collapsed and trimmed, for comparison and headings */
  text: string;
  x: number;
  y: number;
  h: number;
  font: string;
}

export interface Para {
  page: number;
  /** from 1, in document order */
  n: number;
  section: string | null;
  kind: SectionKind | null;
  lines: Line[];
}

export interface Layout {
  paras: Para[];
  headings: FoundHeading[];
  texts: string[];
  pagesRead: number;
  pagesCapped: boolean;
  chars: number;
  imrad: boolean;
}

export const MAX_PAGES = 400;
export const MAX_HEADINGS = 200;

const KNOWN =
  /^(abstract|summary|introduction|background|literature review|related work|theory|theoretical framework|argument|analysis|methods?|methodology|materials and methods|data|data and methods|results?|findings|results and discussion|discussion|conclusions?|concluding remarks|final remarks|limitations|notes|acknowledg(?:e)?ments?|funding|conflicts? of interest|declarations?|author contributions|appendix|references|bibliography|works cited|endnotes)\.?$/i;
const NUMBERED = /^(\d{1,2}(?:\.\d{1,2}){0,3})\.?\s+(\p{Lu}[\p{L}\p{N}\s,:;'’()&/-]{1,120})$/u;
const ROMAN = /^([IVX]{1,4})\.\s+(\p{Lu}[\p{L}\s,:'’-]{1,120})$/u;
const REFERENCES = /^(?:(?:\d{1,2}|[IVX]{1,4})\.?\s+)?(references|bibliography|works cited|literature cited|reference list|endnotes)\.?$/i;
const ABSTRACT_LEAD = /^abstract\b[\s:.—–-]*/i;
const TERMINAL = /[.?!:"”’)\]]$/;

const KIND_OF: [RegExp, SectionKind][] = [
  [/^(abstract|summary)$/, 'abstract'],
  [/^(introduction|background|literature review|related work)$/, 'introduction'],
  [/^(methods?|methodology|materials and methods|data and methods|data|study design|participants)$/, 'methods'],
  [/^(results?|findings|results and discussion)$/, 'results'],
  [/^(discussion|general discussion|limitations)$/, 'discussion'],
  [/^(conclusions?|concluding remarks|final remarks|summary and conclusions?)$/, 'conclusion'],
];

/** The heading's words without its number, lower-cased. */
function bare(text: string): string {
  return text
    .replace(/^(?:\d{1,2}(?:\.\d{1,2})*\.?|[IVX]{1,4}\.)\s+/, '')
    .replace(/[.:]$/, '')
    .trim()
    .toLowerCase();
}

export function sectionKind(heading: string | null): SectionKind | null {
  if (!heading) return null;
  const b = bare(heading);
  for (const [re, kind] of KIND_OF) if (re.test(b)) return kind;
  return null;
}

const wordCount = (s: string) => (s.match(/\S+/g) ?? []).length;
const collapse = (s: string) => s.replace(/\s+/g, ' ').trim();

/** Consecutive items into lines: a line ends after an item marked EOL, or where the baseline moves. */
function linesOf(items: readonly PageItem[], page: number, text: string): Line[] {
  const out: Line[] = [];
  let at = 0;
  let start = 0;
  let cur: { x: number | null; y: number | null; h: number; fonts: Map<string, number> } = { x: null, y: null, h: 0, fonts: new Map() };
  const close = (end: number) => {
    const raw = text.slice(start, end);
    if (raw.trim() && cur.y !== null) {
      const font = [...cur.fonts].sort((a, b) => b[1] - a[1])[0]?.[0] ?? '';
      out.push({ page, start, end, text: collapse(raw), x: cur.x ?? 0, y: cur.y, h: cur.h || 10, font });
    }
    start = end;
    cur = { x: null, y: null, h: 0, fonts: new Map() };
  };
  for (const it of items) {
    const blank = !it.s.trim();
    if (!blank && cur.y !== null && Math.abs(it.y - cur.y) > Math.max(2, 0.5 * Math.max(cur.h, it.h))) close(at);
    if (!blank) {
      if (cur.x === null) cur.x = it.x;
      if (cur.y === null) cur.y = it.y;
      cur.h = Math.max(cur.h, it.h);
      cur.fonts.set(it.f, (cur.fonts.get(it.f) ?? 0) + it.s.length);
    }
    at += it.s.length;
    if (it.eol) close(at);
  }
  close(at);
  return out;
}

/** Folded for repeat detection: page numbers and years differ from page to page, the words do not. */
const repeatKey = (s: string) => s.toLowerCase().replace(/\d+/g, '#').replace(/\s+/g, ' ').trim();

export function layout(pages: readonly (readonly PageItem[])[]): Layout {
  const pagesCapped = pages.length > MAX_PAGES;
  const read = pages.slice(0, MAX_PAGES);
  const texts = read.map((items) => pageText(items));
  const all = read.map((items, i) => linesOf(items, i + 1, texts[i]!));

  // A second, hidden copy of the text (some publishers' review layers): the same words again on the page.
  // The first copy is kept; a later line with the same words at the same height, or any later copy of a long line, goes.
  for (let p = 0; p < all.length; p++) {
    const seen: Line[] = [];
    all[p] = all[p]!.filter((l) => {
      const dup = seen.some((o) => o.text === l.text && (Math.abs(o.y - l.y) < 1 || l.text.length > 25));
      if (!dup) seen.push(l);
      return !dup;
    });
  }

  // Running heads and feet: the same short line on more than a third of the pages.
  const onPages = new Map<string, number>();
  for (const lines of all) {
    for (const k of new Set(lines.filter((l) => wordCount(l.text) <= 20).map((l) => repeatKey(l.text)))) {
      onPages.set(k, (onPages.get(k) ?? 0) + 1);
    }
  }
  const running = new Set([...onPages].filter(([, c]) => c > Math.max(2, read.length / 3)).map(([k]) => k));
  const kept = all.map((lines) => lines.filter((l) => !(wordCount(l.text) <= 20 && running.has(repeatKey(l.text)))));

  // The body's font and size: the most common by characters.
  const fontChars = new Map<string, number>();
  const sizeChars = new Map<number, number>();
  for (const lines of kept) {
    for (const l of lines) {
      fontChars.set(l.font, (fontChars.get(l.font) ?? 0) + l.text.length);
      const h = Math.round(l.h * 2) / 2;
      sizeChars.set(h, (sizeChars.get(h) ?? 0) + l.text.length);
    }
  }
  const bodyFont = [...fontChars].sort((a, b) => b[1] - a[1])[0]?.[0] ?? '';
  const bodySize = [...sizeChars].sort((a, b) => b[1] - a[1])[0]?.[0] ?? 10;

  // One stream of lines, cut at the references.
  const stream: Line[] = [];
  let cut = false;
  for (const lines of kept) {
    for (const l of lines) {
      if (REFERENCES.test(l.text)) {
        stream.push(l);
        cut = true;
        break;
      }
      stream.push(l);
    }
    if (cut) break;
  }

  const headingLevel = (i: number): 1 | 2 | 0 => {
    const l = stream[i]!;
    const t = l.text;
    const words = wordCount(t);
    if (t.length < 3 || words > 12 || /[,;]$/.test(t)) return 0;
    if (KNOWN.test(t) || KNOWN.test(bare(t))) return 1;
    if (REFERENCES.test(t)) return 1;
    const num = NUMBERED.exec(t);
    // not an affiliation or an address: "2 Department of ..., NJ 08901, USA"
    const plain = num && !/[.]$/.test(t) && /\p{L}{2}/u.test(num[2]!) && !/\d{3,}/.test(num[2]!) && (num[2]!.match(/,/g) ?? []).length <= 2;
    if (plain) return num[1]!.includes('.') ? 2 : 1;
    if (ROMAN.test(t) && !/[.]$/.test(t)) return 1;
    // A short line set apart by its type, after a finished paragraph and before body text.
    const styled = l.font !== bodyFont || l.h >= bodySize * 1.15;
    if (!styled || !/^\p{Lu}/u.test(t) || /[.,;:]$/.test(t)) return 0;
    if (/[\d*@†‡§]/.test(t) || /^(fig\.?|figure|table|tab\.)\s/i.test(t)) return 0;
    const prev = stream[i - 1];
    const next = stream[i + 1];
    if (prev && prev.page === l.page && !TERMINAL.test(prev.text) && prev.font === bodyFont) return 0;
    if (!next || next.font !== bodyFont || next.h >= bodySize * 1.15) return 0;
    return l.h >= bodySize * 1.15 ? 1 : 2;
  };

  const paras: Para[] = [];
  const headings: FoundHeading[] = [];
  const kinds = new Set<SectionKind>();
  let section: string | null = null;
  let kind: SectionKind | null = null;
  let current: Para | null = null;
  let chars = 0;
  const open = (l: Line) => {
    current = { page: l.page, n: paras.length + 1, section, kind, lines: [l] };
    paras.push(current);
  };

  for (let i = 0; i < stream.length; i++) {
    const l = stream[i]!;
    chars += l.text.length;
    const level = headingLevel(i);
    if (level) {
      if (headings.length < MAX_HEADINGS) {
        const last = headings[headings.length - 1];
        if (!last || last.text !== l.text) headings.push({ text: l.text, page: l.page, level });
      }
      // A passage names the nearest heading. The section's kind (for weights) changes at a top-level heading, or at a
      // subheading that names a kind; a subheading under methods, results or discussion keeps its parent's kind.
      section = l.text;
      const named = sectionKind(l.text);
      if (named) kind = named;
      else if (level === 1 || (kind !== 'methods' && kind !== 'results' && kind !== 'discussion')) kind = null;
      if (kind) kinds.add(kind);
      current = null;
      continue;
    }
    if (REFERENCES.test(l.text)) break;
    let lead = false;
    if (ABSTRACT_LEAD.test(l.text) && wordCount(l.text) > 3) {
      section = 'Abstract';
      kind = 'abstract';
      kinds.add('abstract');
      lead = true;
    }
    const cur = current as Para | null;
    const last = cur?.lines[cur.lines.length - 1];
    const contiguous = !!last && last.page === l.page && !texts[l.page - 1]!.slice(last.end, l.start).trim();
    const h = Math.max(l.h, last?.h ?? 0);
    // y grows up the page, so reading down makes `down` positive; a column change makes it negative and breaks nothing.
    const down = last ? last.y - l.y : 0;
    // a line pitch is about 1.2 type sizes; a gap of more than one and a half pitches starts a paragraph
    const gap = !!last && down > 1.5 * 1.2 * h;
    // Up the page: a new column to the right in the same type carries on; anything else (a caption at the top of the
    // page, a box, a footnote read out of order) starts afresh.
    const jump = !!last && down < -h && !(l.x > last.x + 5 * h && l.font === last.font && Math.abs(l.h - last.h) < 0.5);
    const indent = !!last && down > 0 && l.x - last.x > 0.5 * h && l.x - last.x < 4 * h && TERMINAL.test(last.text);
    if (!cur || !contiguous || gap || jump || indent || lead) open(l);
    else cur.lines.push(l);
  }

  return { paras, headings, texts, pagesRead: read.length, pagesCapped, chars, imrad: kinds.size >= 3 };
}
