/**
 * What a reader typed, taken apart for matching and for the indexes that want terms rather than the raw query.
 * Pure and client-safe.
 *
 * Each index receives the query in its own form: Crossref, PubMed and Europe PMC take it as typed (their engines
 * stem, expand MeSH and weigh fields themselves), arXiv and DataCite take `parseQueryTerms`' terms, and the ranking
 * matches titles against the stemmed terms.
 */

const STOPWORDS = new Set(['a', 'an', 'and', 'by', 'for', 'in', 'of', 'on', 'the', 'to', 'with']);
const MAX_TERMS = 8;

export interface ParsedQuery {
  /** Folded, stopword-free terms, at most 8, in the order typed. */
  terms: string[];
  /** Quoted phrases, folded. */
  phrases: string[];
  /** True when the query uses upper-case AND, OR or NOT, or a `[` field tag. */
  operators: boolean;
}

/** NFKC, then case and diacritics folded: the form every comparison uses. */
export function fold(s: string): string {
  return s.normalize('NFKC').normalize('NFKD').replace(/\p{M}/gu, '').toLowerCase();
}

/** Split on anything that is not a letter or a digit, so hyphenated words give both parts. */
export function words(s: string): string[] {
  return fold(s)
    .split(/[^\p{L}\p{N}]+/u)
    .filter(Boolean);
}

export function parseQueryTerms(q: string): ParsedQuery {
  const raw = q.normalize('NFKC');
  const operators = /\b(AND|OR|NOT)\b/.test(raw) || raw.includes('[');
  const phrases: string[] = [];
  const rest = raw.replace(/"([^"]+)"/g, (_, p: string) => {
    const phrase = words(p).join(' ');
    if (phrase) phrases.push(phrase);
    return ` ${p} `;
  });
  const terms: string[] = [];
  for (const w of words(rest)) {
    if (w.length < 2 || STOPWORDS.has(w)) continue;
    if (operators && (w === 'and' || w === 'or' || w === 'not')) continue;
    if (!terms.includes(w)) terms.push(w);
    if (terms.length >= MAX_TERMS) break;
  }
  return { terms, phrases, operators };
}

/** A crude stem for matching only: `-ies` becomes `y`; `-es`, `-s`, `-ing` and `-ed` go from words over 4 letters. */
export function stem(w: string): string {
  if (w.length > 4 && w.endsWith('ies')) return `${w.slice(0, -3)}y`;
  if (w.length > 4) {
    for (const suffix of ['ing', 'es', 'ed', 's']) if (w.endsWith(suffix)) return w.slice(0, -suffix.length);
  }
  return w;
}

/** The cache key of a query: whitespace collapsed, lower-cased unless it uses operators (so `CRISPR` = `crispr`). */
export function queryKey(q: string): string {
  const collapsed = q.normalize('NFKC').replace(/\s+/g, ' ').trim();
  return parseQueryTerms(collapsed).operators ? collapsed : collapsed.toLowerCase();
}

/**
 * The query as typed, made safe to wrap in `( … )` ahead of an index's filters (PubMed, Europe PMC): an unmatched
 * double quote is dropped, a `)` with no `(` before it is dropped, and a `(` never closed is closed. Balanced groups the
 * reader wrote are kept. Without this, `crispr) OR (cancer` would close the wrapper early and the filters after it
 * (open access, year, type) would stop applying to part of the results.
 */
export function groupSafe(q: string): string {
  let text = q;
  if ((text.match(/"/g)?.length ?? 0) % 2 === 1) {
    const last = text.lastIndexOf('"');
    text = text.slice(0, last) + text.slice(last + 1);
  }
  let out = '';
  let depth = 0;
  let quoted = false;
  for (const ch of text) {
    if (ch === '"') quoted = !quoted;
    else if (!quoted && ch === '(') depth++;
    else if (!quoted && ch === ')') {
      if (depth === 0) continue;
      depth--;
    }
    out += ch;
  }
  return out + ')'.repeat(depth);
}
