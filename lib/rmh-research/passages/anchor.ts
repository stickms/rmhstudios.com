/**
 * Finding a quote in a page's text again. The reader's find, the passages panel and (from F2) highlights all join a
 * page's pdf.js items the same way, `items.map(i => i.s).join('')`, so an offset means the same thing everywhere.
 * Comparison folds case and accents and ignores whitespace and hyphens, because pdf.js splits lines and words in ways
 * the printed page does not show.
 */
import type { PageItem } from './types';

/**
 * Folds one character for find: lower case, accents dropped, one character in and one out, so an offset into the
 * folded text is the same offset into the page's own text and a match can be painted where it sits.
 */
export function foldChar(c: string): string {
  const lower = c.toLowerCase();
  if (lower.length !== 1) return c;
  const bare = lower.normalize('NFD').replace(/\p{M}+/gu, '');
  return bare.length === 1 ? bare : lower;
}

/** Folds a string one UTF-16 unit at a time (DOM offsets count units), so the result is exactly as long. */
export function foldText(s: string): string {
  let out = '';
  for (let i = 0; i < s.length; i++) out += foldChar(s.charAt(i));
  return out;
}

/** The page's text as the reader joins it: pdf.js items end to end, nothing inserted. */
export function pageText(items: readonly PageItem[]): string {
  let out = '';
  for (const it of items) out += it.s;
  return out;
}

/** Whitespace, the soft hyphen and the hyphens a line break leaves. */
const SKIP = /[\s­‐‑-]/;

/** The comparison form of a quote: folded, with whitespace and hyphens removed. */
export function quoteKey(s: string): string {
  let out = '';
  const f = foldText(s);
  for (let i = 0; i < f.length; i++) {
    const c = f.charAt(i);
    if (!SKIP.test(c)) out += c;
  }
  return out;
}

/** The key of `hay` plus, for each key character, the raw offset it came from. */
function keyed(hay: string): { key: string; at: number[] } {
  const f = foldText(hay);
  let key = '';
  const at: number[] = [];
  for (let i = 0; i < f.length; i++) {
    const c = f.charAt(i);
    if (SKIP.test(c)) continue;
    key += c;
    at.push(i);
  }
  return { key, at };
}

function occurrences(hay: string, quote: string): [number, number][] {
  const needle = quoteKey(quote);
  if (!needle) return [];
  const { key, at } = keyed(hay);
  const out: [number, number][] = [];
  let i = key.indexOf(needle);
  while (i !== -1) {
    out.push([at[i]!, at[i + needle.length - 1]! + 1]);
    i = key.indexOf(needle, i + 1);
  }
  return out;
}

/**
 * Where `quote` sits in `hay`, as raw offsets [start, end). With several occurrences the one nearest `hint` wins, so a
 * phrase repeated on a page is painted where the passage was found. Null when it is not there.
 */
export function locateQuote(hay: string, quote: string, hint?: number): [number, number] | null {
  const all = occurrences(hay, quote);
  if (!all.length) return null;
  if (hint === undefined) return all[0]!;
  let best = all[0]!;
  for (const o of all) if (Math.abs(o[0] - hint) < Math.abs(best[0] - hint)) best = o;
  return best;
}

/** A quote with 32 characters of context on each side, the form a highlight is stored in (F2). */
export function textQuote(hay: string, start: number, end: number): { exact: string; prefix: string; suffix: string } {
  return {
    exact: hay.slice(start, end),
    prefix: hay.slice(Math.max(0, start - 32), start),
    suffix: hay.slice(end, end + 32),
  };
}

/** How many key characters two strings share at their ends (`fromEnd`) or starts. */
function sharedEdge(a: string, b: string, fromEnd: boolean): number {
  const ka = quoteKey(a);
  const kb = quoteKey(b);
  let n = 0;
  const max = Math.min(ka.length, kb.length);
  while (n < max) {
    const ca = fromEnd ? ka.charAt(ka.length - 1 - n) : ka.charAt(n);
    const cb = fromEnd ? kb.charAt(kb.length - 1 - n) : kb.charAt(n);
    if (ca !== cb) break;
    n++;
  }
  return n;
}

/**
 * Finds a stored quote again after the text it was taken from may have shifted: the occurrence whose surrounding text
 * matches the stored prefix and suffix best, then the one nearest the stored offset. Null when the words are gone.
 */
export function reanchor(
  hay: string,
  q: { exact: string; prefix: string; suffix: string; start?: number },
): [number, number] | null {
  const all = occurrences(hay, q.exact);
  if (!all.length) return null;
  let best = all[0]!;
  let bestScore = -1;
  for (const [s, e] of all) {
    const score =
      sharedEdge(hay.slice(Math.max(0, s - 48), s), q.prefix, true) + sharedEdge(hay.slice(e, e + 48), q.suffix, false);
    const nearer = q.start !== undefined && Math.abs(s - q.start) < Math.abs(best[0] - q.start);
    if (score > bestScore || (score === bestScore && nearer)) {
      best = [s, e];
      bestScore = score;
    }
  }
  return best;
}
