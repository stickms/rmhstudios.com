/** Edits made to many files at once: numbering a list into discs, sorting it, titles from a pasted list, and text tools. Pure. */
import { toInt } from './bytes';
import type { FieldId, Fields } from './types';

export interface NumberingOptions {
  /** The first number. */
  start: number;
  /** Start again at each disc; otherwise count on across them. */
  restart: boolean;
  /** Write how many there are, too. */
  totals: boolean;
}

export const DEFAULT_NUMBERING: NumberingOptions = { start: 1, restart: true, totals: true };

export interface OrderFields {
  order: FieldId;
  total?: FieldId | undefined;
  part?: FieldId | undefined;
  partTotal?: FieldId | undefined;
}

const partOf = (f: Fields, part: FieldId | undefined): number => (part && toInt(f[part])) || 1;

/** The number fields each file in `list` should have, by its place in the list. */
export function numberList(list: readonly Fields[], by: OrderFields, o: NumberingOptions): Fields[] {
  const parts = list.map((f) => partOf(f, by.part));
  const discs = Math.max(1, ...parts);
  const several = discs > 1;
  const counts = new Map<number, number>();
  const sizes = new Map<number, number>();
  for (const p of parts) sizes.set(p, (sizes.get(p) ?? 0) + 1);
  return list.map((f, i) => {
    const p = parts[i]!;
    const key = o.restart ? p : 0;
    const n = counts.get(key) ?? 0;
    counts.set(key, n + 1);
    const out: Fields = { [by.order]: String(o.start + n) };
    if (by.total) out[by.total] = o.totals ? String(o.start - 1 + (o.restart ? sizes.get(p)! : list.length)) : '';
    // One disc needs no number, unless the file already gives it one.
    if (by.part && (several || f[by.part])) {
      out[by.part] = String(p);
      if (by.partTotal) out[by.partTotal] = o.totals ? String(discs) : '';
    } else if (by.partTotal && f[by.partTotal] && !several) out[by.partTotal] = '';
    return out;
  });
}

/** The disc of every file after the one at `index` starts a new disc: it and all after it move up one. */
export function startPart(parts: readonly number[], index: number): number[] {
  return parts.map((p, i) => (i >= index ? p + 1 : p));
}

/** The file at `index`, which starts a disc, joins the one before: it and all after it move back. */
export function joinPart(parts: readonly number[], index: number): number[] {
  const step = parts[index]! - (parts[index - 1] ?? parts[index]!);
  return parts.map((p, i) => (i >= index ? Math.max(1, p - step) : p));
}

/** The disc of a file moved to `index`: that of the file above it, or below when it is first. */
export function partAfterMove(parts: readonly number[], index: number): number {
  return parts[index - 1] ?? parts[index + 1] ?? 1;
}

export type SortBy = 'number' | 'name' | 'title';

const collator = new Intl.Collator('en', { numeric: true, sensitivity: 'base' });

export function compareFiles(a: { name: string; fields: Fields }, b: { name: string; fields: Fields }, by: SortBy, f: OrderFields | null): number {
  const name = () => collator.compare(a.name, b.name);
  if (by === 'name' || !f) return by === 'title' ? collator.compare(a.fields.title ?? a.name, b.fields.title ?? b.name) || name() : name();
  if (by === 'title') return collator.compare(a.fields.title ?? a.name, b.fields.title ?? b.name) || name();
  const last = Number.MAX_SAFE_INTEGER;
  const number = (x: Fields) => {
    const n = parseFloat(x[f.order] ?? '');
    return Number.isFinite(n) ? n : last;
  };
  return partOf(a.fields, f.part) - partOf(b.fields, f.part) || number(a.fields) - number(b.fields) || name();
}

/**
 * Titles from pasted lines, one per file. A leading number and a trailing length are dropped when every line has them, so
 * a list copied from a shop or an encyclopedia needs no cleaning, and "99 Problems" alone stays whole.
 */
export function parseTitles(text: string): string[] {
  let lines = text.split(/\r?\n/).map((l) => l.replace(/\t+/g, ' ').trim()).filter(Boolean);
  const trim = (re: RegExp) => {
    if (lines.length > 1 && lines.every((l) => re.test(l) && l.replace(re, '').trim())) lines = lines.map((l) => l.replace(re, '').trim());
  };
  trim(/^\(?\d{1,3}\s*[.)\]:–-]*\s+/);
  trim(/[\s([]+\d{1,2}(?::\d\d){1,2}[\])]?$/);
  if (lines.length > 1 && lines.every((l) => /^["“].*["”]$/.test(l))) lines = lines.map((l) => l.slice(1, -1).trim());
  return lines;
}

export type CaseStyle = 'title' | 'sentence' | 'upper' | 'lower';

/** Words English titles leave small, unless they come first or last. */
const SMALL = new Set(['a', 'an', 'and', 'as', 'at', 'but', 'by', 'for', 'from', 'in', 'nor', 'of', 'on', 'or', 'the', 'to', 'vs', 'via', 'with']);

export function changeCase(text: string, style: CaseStyle): string {
  if (style === 'upper') return text.toUpperCase();
  const lower = text.toLowerCase();
  if (style === 'lower') return lower;
  const capital = (w: string) => w.replace(/\p{L}/u, (c) => c.toUpperCase());
  if (style === 'sentence') return capital(lower);
  const words = lower.split(/(\s+)/);
  const last = words.length - 1;
  return words.map((w, i) => (i % 2 || (i && i !== last && SMALL.has(w) && !/[:.\-–(]$/.test(words[i - 2] ?? '')) ? w : capital(w))).join('');
}

/** `find` in `text`, replaced everywhere it occurs, as typed or without regard to case. */
export function replaceText(text: string, find: string, replace: string, matchCase: boolean): string {
  if (!find) return text;
  return text.replace(new RegExp(find.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'), matchCase ? 'gu' : 'giu'), () => replace);
}

/** Without spaces at the ends, doubled spaces, or underscores where the text has no spaces at all. */
export function tidyText(text: string): string {
  const spaced = text.trim().includes(' ') ? text : text.replace(/_/g, ' ');
  return spaced.replace(/[ \t\u00a0]+/g, ' ').replace(/ *\n */g, '\n').trim();
}
