/**
 * The composer's parser: a question as typed, read into conditions and the search parameters those conditions are.
 *
 * It knows only what the API can filter, and so it is small and strict. It reads
 *   - an identifier (a DOI, PMID, PMCID, arXiv id, OpenAlex id, ORCID) through `parseQuery`, which opens the object;
 *   - "open access" (`oa=1`);
 *   - years: since, after, from, before, until, in, a range ("2020 to 2026", "2020-2026", "between 2020 and 2026");
 *   - the 26 field names after "in", in English and in the words the caller gives for the reader's language;
 *   - NOT: "not x", "without x", "-x", the form the indexes take as `NOT x`;
 *   - order words ("most cited", "newest"), which set `sort` and draw no condition;
 *   - and everything left over, the words the search is about.
 * A question with nothing recognised in it is passed through untouched (same characters, same URL), so a plain
 * search is never rewritten. A question that already uses an index's own syntax (AND, OR, brackets, field tags) is
 * the reader's own query and is passed through too.
 *
 * Pure and client-safe. The URL is the state: `compose(q).search` is always a `ResearchSearch` that
 * `parseResearchSearch` returns unchanged, and `conditionsOf(search)` draws any search back as conditions, so a
 * question, its conditions and its address agree (`compose.test.ts` holds both directions).
 */
import { FIELDS } from './scholar/fields';
import { parseQuery } from './scholar/ids';
import type { QueryIntent } from './scholar/types';
import type { ResearchSearch } from './params';

export type Condition =
  | { kind: 'about'; text: string }
  | { kind: 'not'; text: string }
  | { kind: 'field'; field: number }
  | { kind: 'years'; from: number | null; to: number | null }
  | { kind: 'oa' };

/** The filters a count is asked for: a prefix of the conditions, as the search parameters. */
export interface CountFilters {
  q?: string;
  field?: number;
  from?: number;
  to?: number;
  oa?: '1';
}

export interface Composition {
  /** An identifier, when the whole question is one: the search opens its object and there are no conditions. */
  identifier: Exclude<QueryIntent, { kind: 'text' }> | null;
  /** In the drawn order: about, field, years, open access, not. */
  conditions: Condition[];
  /** The search the conditions are. `parseResearchSearch(search)` equals it. */
  search: ResearchSearch;
  /** An order word was read. It sets `search.sort` and has no condition. */
  sort: 'cited' | 'newest' | null;
  /** The question uses an index's own syntax and was passed through as typed. */
  passthrough: boolean;
}

/** Words for the reader's language, added to the English ones. Every list is matched case and accent insensitively. */
export interface Lexicon {
  openAccess: readonly string[];
  mostCited: readonly string[];
  newest: readonly string[];
  not: readonly string[];
  /** The field names in the reader's language (the English ones are always known). */
  fields: Readonly<Record<number, string>>;
}

const YEAR_MIN = 1500;
const YEAR_MAX = 2100;
const Q_MAX = 300;

const EN = {
  openAccess: ['open access', 'open-access', 'free to read', 'free full text'],
  mostCited: ['most cited', 'highly cited', 'highest cited'],
  newest: ['newest', 'latest', 'most recent'],
  not: ['not', 'without', 'excluding'],
};

/** What a field is also called, in English. The 26 names themselves come from `FIELDS`. */
const FIELD_ALIASES: Record<number, readonly string[]> = {
  26: ['math', 'maths'],
  31: ['physics', 'astronomy'],
  11: ['biology', 'agriculture'],
  13: ['biochemistry', 'genetics', 'molecular biology'],
  20: ['economics', 'finance', 'econometrics'],
  14: ['business', 'management', 'accounting'],
  12: ['humanities', 'arts'],
  19: ['earth science', 'geology'],
  23: ['environment', 'environmental sciences'],
  25: ['materials'],
  24: ['immunology', 'microbiology'],
  30: ['pharmacology', 'toxicology'],
  17: ['computing'],
  33: ['social science'],
  18: ['decision science'],
  32: ['psychology'],
};

/** The words that put a field or a year after them: English and the shipped languages' short prepositions. */
const IN_WORDS = ['in', 'within', 'في', 'en', 'dans', 'em', 'в', '在'];
const FROM_WORDS = ['since', 'from', 'ab', 'depuis', 'desde', 'منذ', 'من'];
const AFTER_WORDS = ['after', 'nach', 'après', 'después', 'بعد'];
const BEFORE_WORDS = ['before', 'vor', 'avant', 'antes', 'قبل'];
const UNTIL_WORDS = ['until', 'through', 'by', 'bis', 'jusqu', 'hasta', 'حتى'];
const DURING_WORDS = ['during', 'published', 'year'];
/** Between two years: to, until, a dash. */
const RANGE_WORDS = ['to', 'until', 'through', 'bis', 'à', 'a', 'hasta', 'до', '到', '至', 'إلى', 'الى'];
const BETWEEN_WORDS = ['between', 'zwischen', 'entre', 'بين'];
const AND_WORDS = ['and', 'und', 'et', 'y', 'و'];

// ── reading ─────────────────────────────────────────────────────────────

/** Arabic-Indic and Persian digits to Western ones, so "٢٠٢٠" is read as 2020. */
function westernDigits(s: string): string {
  return s.replace(/[٠-٩۰-۹]/g, (d) => String((d.codePointAt(0) ?? 0) & 0xf));
}

function foldWord(s: string): string {
  return westernDigits(s)
    .normalize('NFKD')
    .replace(/\p{M}/gu, '')
    .toLowerCase()
    .replace(/^[^\p{L}\p{N}-]+|[^\p{L}\p{N}]+$/gu, '');
}

/** A word with a plural `s` taken off, so "social science" finds "Social Sciences". */
function stemWord(w: string): string {
  return w.length > 3 && w.endsWith('s') ? w.slice(0, -1) : w;
}

interface Token {
  raw: string;
  /** Folded for matching. */
  norm: string;
  quoted: boolean;
}

function tokenize(input: string): Token[] {
  const out: Token[] = [];
  const re = /"[^"]*"|[^\s,;]+/gu;
  for (const m of input.matchAll(re)) {
    const raw = m[0];
    out.push({ raw, norm: raw.startsWith('"') ? '' : foldWord(raw), quoted: raw.startsWith('"') && raw.length > 2 && raw.endsWith('"') });
  }
  return out;
}

function phraseWords(phrase: string): string[] {
  return phrase.split(/\s+/u).map(foldWord).filter(Boolean);
}

/** Whether `phrase` (words) starts at tokens[i]; the number of tokens it takes, or 0. */
function matchPhrase(tokens: readonly Token[], i: number, words: readonly string[], stem = false): number {
  if (!words.length || i + words.length > tokens.length) return 0;
  for (let k = 0; k < words.length; k++) {
    const t = tokens[i + k];
    if (!t || t.quoted || t.raw.startsWith('"')) return 0;
    const a = stem ? stemWord(t.norm) : t.norm;
    const b = stem ? stemWord(words[k] ?? '') : words[k];
    if (a !== b) return 0;
  }
  return words.length;
}

/** The longest of `phrases` that starts at tokens[i], as its token count (0 for none). */
function matchAny(tokens: readonly Token[], i: number, phrases: readonly string[], stem = false): number {
  let best = 0;
  for (const p of phrases) best = Math.max(best, matchPhrase(tokens, i, phraseWords(p), stem));
  return best;
}

function isWord(token: Token | undefined, words: readonly string[]): boolean {
  return !!token && !token.quoted && !token.raw.startsWith('"') && words.includes(token.norm);
}

/** A year (1500 to 2100) as a whole token. */
function yearOf(token: Token | undefined): number | null {
  if (!token || token.quoted) return null;
  return /^\d{4}$/.test(token.norm) ? inRange(Number(token.norm)) : null;
}

function inRange(n: number): number | null {
  return Number.isInteger(n) && n >= YEAR_MIN && n <= YEAR_MAX ? n : null;
}

/** "2020-2026", "2020–2026" as one token. */
function dashedRange(token: Token | undefined): [number, number] | null {
  if (!token || token.quoted) return null;
  const m = /^(\d{4})\s*[-–—−~]\s*(\d{4})$/u.exec(westernDigits(token.raw).replace(/[.,;:]+$/u, ''));
  if (!m) return null;
  const a = inRange(Number(m[1]));
  const b = inRange(Number(m[2]));
  return a != null && b != null ? [a, b] : null;
}

interface YearRead {
  from: number | null;
  to: number | null;
  /** The tokens it took. */
  used: number;
}

/** A year phrase at tokens[i], or null. Ranges need no leading word; a single year needs one (so "COVID 2020" stays words). */
function readYears(tokens: readonly Token[], i: number): YearRead | null {
  const t0 = tokens[i];
  const dash = dashedRange(t0);
  if (dash) return { from: Math.min(...dash), to: Math.max(...dash), used: 1 };
  // 2020 to 2026
  const y0 = yearOf(t0);
  if (y0 != null && isWord(tokens[i + 1], RANGE_WORDS)) {
    const y1 = yearOf(tokens[i + 2]);
    if (y1 != null) return { from: Math.min(y0, y1), to: Math.max(y0, y1), used: 3 };
  }
  // between 2020 and 2026
  if (isWord(t0, BETWEEN_WORDS)) {
    const a = yearOf(tokens[i + 1]);
    const b = yearOf(tokens[i + 3]);
    if (a != null && b != null && isWord(tokens[i + 2], AND_WORDS)) return { from: Math.min(a, b), to: Math.max(a, b), used: 4 };
  }
  // since / from / after / before / until / in <year>, and from 2020 to 2026
  const y = yearOf(tokens[i + 1]);
  if (y == null || !t0) return null;
  const w = t0.norm;
  if (FROM_WORDS.includes(w)) {
    const y2 = isWord(tokens[i + 2], RANGE_WORDS) ? yearOf(tokens[i + 3]) : null;
    if (y2 != null) return { from: Math.min(y, y2), to: Math.max(y, y2), used: 4 };
    return { from: y, to: null, used: 2 };
  }
  if (AFTER_WORDS.includes(w)) return y < YEAR_MAX ? { from: y + 1, to: null, used: 2 } : null;
  if (BEFORE_WORDS.includes(w)) return y > YEAR_MIN ? { from: null, to: y - 1, used: 2 } : null;
  if (UNTIL_WORDS.includes(w)) return { from: null, to: y, used: 2 };
  if (IN_WORDS.includes(w) || DURING_WORDS.includes(w)) return { from: y, to: y, used: 2 };
  return null;
}

interface FieldEntry {
  id: number;
  words: string[];
}

function fieldEntries(extra: Readonly<Record<number, string>>): FieldEntry[] {
  const out: FieldEntry[] = [];
  for (const f of FIELDS) {
    const names = [f.name, ...(FIELD_ALIASES[f.id] ?? []), extra[f.id] ?? ''].filter(Boolean);
    for (const n of names) out.push({ id: f.id, words: phraseWords(n) });
  }
  // The longest name first, so "Social Sciences" is not read as the shorter "Social" of another.
  return out.sort((a, b) => b.words.length - a.words.length);
}

/** True for the reader's own index syntax: upper-case AND/OR, brackets, field tags. */
function usesOperators(input: string): boolean {
  return /(?:^|\s)(?:AND|OR)(?:\s|$)/.test(input) || /[()[\]{}]/.test(input) || /\bNOT\b.*\b(?:AND|OR)\b/.test(input);
}

const clampQ = (s: string) => s.slice(0, Q_MAX);

/** The negated terms as the indexes take them: ` NOT word` or ` NOT "a phrase"`. */
function notSuffix(nots: readonly string[]): string {
  return nots.map((n) => ` NOT ${/\s/.test(n) && !n.startsWith('"') ? `"${n}"` : n}`).join('');
}

/** The question, read. See the file comment for what it knows. */
export function compose(input: string, extra: Partial<Lexicon> = {}): Composition {
  const trimmed = input.trim();
  const empty: Composition = { identifier: null, conditions: [], search: {}, sort: null, passthrough: false };
  if (!trimmed) return empty;

  const intent = parseQuery(trimmed);
  if (intent.kind !== 'text') {
    return { ...empty, identifier: intent, search: { q: clampQ(trimmed) } };
  }
  if (usesOperators(trimmed)) {
    return { ...empty, search: { q: clampQ(trimmed) }, conditions: conditionsOf({ q: clampQ(trimmed) }), passthrough: true };
  }

  const lex = {
    openAccess: [...EN.openAccess, ...(extra.openAccess ?? [])],
    mostCited: [...EN.mostCited, ...(extra.mostCited ?? [])],
    newest: [...EN.newest, ...(extra.newest ?? [])],
    not: [...EN.not, ...(extra.not ?? [])].map(foldWord),
  };
  const fields = fieldEntries(extra.fields ?? {});
  const tokens = tokenize(trimmed);

  const about: string[] = [];
  const nots: string[] = [];
  let field: number | null = null;
  let from: number | null = null;
  let to: number | null = null;
  let oa = false;
  let sort: 'cited' | 'newest' | null = null;
  let recognised = false;

  /** Whether a condition phrase (not a plain word) starts at tokens[i]. */
  const startsCondition = (i: number): boolean =>
    matchAny(tokens, i, lex.openAccess) > 0 ||
    matchAny(tokens, i, lex.mostCited) > 0 ||
    matchAny(tokens, i, lex.newest) > 0 ||
    readYears(tokens, i) != null ||
    (isWord(tokens[i], IN_WORDS) && fields.some((f) => matchPhrase(tokens, i + 1, f.words, true) > 0));

  for (let i = 0; i < tokens.length; ) {
    const tok = tokens[i];
    if (!tok) break;
    if (tok.raw.startsWith('"')) {
      about.push(tok.raw);
      i++;
      continue;
    }
    // not x, without x, -x
    if (isWord(tok, lex.not) || tok.norm === 'not') {
      const next = tokens[i + 1];
      if (next && !startsCondition(i + 1) && !isWord(next, lex.not)) {
        nots.push(next.raw.startsWith('"') ? next.raw : next.raw.replace(/^[^\p{L}\p{N}]+|[^\p{L}\p{N}]+$/gu, ''));
        recognised = true;
        i += 2;
        continue;
      }
    }
    if (/^-[\p{L}][\p{L}\p{N}-]*$/u.test(tok.raw)) {
      nots.push(tok.raw.slice(1));
      recognised = true;
      i++;
      continue;
    }
    let n = matchAny(tokens, i, lex.mostCited);
    if (n && sort == null) {
      sort = 'cited';
      recognised = true;
      i += n;
      continue;
    }
    n = matchAny(tokens, i, lex.newest);
    if (n && sort == null) {
      sort = 'newest';
      recognised = true;
      i += n;
      continue;
    }
    n = matchAny(tokens, i, lex.openAccess);
    if (n && !oa) {
      oa = true;
      recognised = true;
      i += n;
      continue;
    }
    const years = readYears(tokens, i);
    if (years && (years.from == null || from == null) && (years.to == null || to == null)) {
      if (years.from != null) from = years.from;
      if (years.to != null) to = years.to;
      recognised = true;
      i += years.used;
      continue;
    }
    if (isWord(tok, IN_WORDS) && field == null) {
      const hit = fields.find((f) => matchPhrase(tokens, i + 1, f.words, true) > 0);
      if (hit) {
        field = hit.id;
        recognised = true;
        i += 1 + hit.words.length;
        continue;
      }
    }
    about.push(tok.raw);
    i++;
  }

  const text = recognised ? about.join(' ').trim() : trimmed;
  // A negation needs something to be negated: with no words left, "not x" stays the words it was.
  const hasNots = nots.length > 0 && text.length > 0;
  const aboutText = hasNots || !nots.length ? text : nots.map((n) => `not ${n}`).join(' ');

  const search: ResearchSearch = {};
  const q = clampQ(`${aboutText}${hasNots ? notSuffix(nots) : ''}`.trim());
  if (q) search.q = q;
  if (field != null) search.field = field;
  if (from != null) search.from = from;
  if (to != null) search.to = to;
  if (oa) search.oa = '1';
  if (sort) search.sort = sort;
  return { identifier: null, conditions: conditionsOf(search), search, sort, passthrough: false };
}

// ── conditions and search parameters, both ways ────────────────────────────

/** `q` split into the words it is about and the terms it leaves out (only the `NOT x` tail the composer writes). */
export function splitQuery(q: string | undefined): { about: string; nots: string[] } {
  const text = (q ?? '').trim();
  const m = /^(.*?)((?:\s+NOT\s+(?:"[^"]+"|[^\s"]+))+)$/su.exec(text);
  if (!m || !m[1]?.trim() || /\b(?:AND|OR)\b|[()[\]]/.test(text)) return { about: text, nots: [] };
  const nots = [...(m[2] ?? '').matchAll(/\s+NOT\s+("[^"]+"|[^\s"]+)/gu)].map((x) => x[1] ?? '');
  return { about: m[1].trim(), nots };
}

/** A search drawn as conditions, in the order the composer draws them: about, field, years, open access, then not. */
export function conditionsOf(s: Pick<ResearchSearch, 'q' | 'field' | 'from' | 'to' | 'oa'>): Condition[] {
  const out: Condition[] = [];
  const { about, nots } = splitQuery(s.q);
  if (about) out.push({ kind: 'about', text: about });
  if (s.field) out.push({ kind: 'field', field: s.field });
  if (s.from || s.to) out.push({ kind: 'years', from: s.from ?? null, to: s.to ?? null });
  if (s.oa) out.push({ kind: 'oa' });
  // What is left out comes last: no index counts a NOT, so those rows are the ones drawn uncounted, after every count.
  for (const n of nots) out.push({ kind: 'not', text: n });
  return out;
}

/** The filters of some conditions (a prefix of the tree), as search parameters. */
export function filtersOf(conditions: readonly Condition[]): CountFilters {
  const out: CountFilters = {};
  const about = conditions.find((c) => c.kind === 'about');
  const nots = conditions.filter((c): c is Extract<Condition, { kind: 'not' }> => c.kind === 'not').map((c) => c.text);
  if (about) out.q = clampQ(`${about.text}${notSuffix(nots)}`);
  for (const c of conditions) {
    if (c.kind === 'field') out.field = c.field;
    else if (c.kind === 'years') {
      if (c.from) out.from = c.from;
      if (c.to) out.to = c.to;
    } else if (c.kind === 'oa') out.oa = '1';
  }
  return out;
}

/** The conditions as the part of a search they set: `q`, `field`, `from`, `to`, `oa`. */
export function searchOf(conditions: readonly Condition[]): Pick<ResearchSearch, 'q' | 'field' | 'from' | 'to' | 'oa'> {
  const f = filtersOf(conditions);
  const out: Pick<ResearchSearch, 'q' | 'field' | 'from' | 'to' | 'oa'> = {};
  if (f.q) out.q = f.q;
  if (f.field) out.field = f.field;
  if (f.from) out.from = f.from;
  if (f.to) out.to = f.to;
  if (f.oa) out.oa = '1';
  return out;
}

/** The search without one condition. Dropping the words drops their negations with them. */
export function dropCondition(s: ResearchSearch, c: Condition): ResearchSearch {
  const next: ResearchSearch = { ...s };
  delete next.page;
  switch (c.kind) {
    case 'field':
      delete next.field;
      break;
    case 'years':
      delete next.from;
      delete next.to;
      break;
    case 'oa':
      delete next.oa;
      break;
    case 'about': {
      delete next.q;
      break;
    }
    case 'not': {
      const { about, nots } = splitQuery(s.q);
      const rest = nots.filter((n) => n !== c.text);
      const q = `${about}${notSuffix(rest)}`.trim();
      if (q) next.q = q;
      else delete next.q;
      break;
    }
  }
  return next;
}

/** The conditions a search has, each with the conditions before it: what each count is asked for. */
export function prefixes(conditions: readonly Condition[]): Condition[][] {
  return conditions.map((_, i) => conditions.slice(0, i + 1));
}

/** The merge of a question's parse over the filters already kept (the search page's own): what is typed wins. */
export function mergeKept(parsed: ResearchSearch, kept: Pick<ResearchSearch, 'field' | 'from' | 'to' | 'oa'> | undefined): ResearchSearch {
  const out: ResearchSearch = { ...parsed };
  if (!kept) return out;
  if (out.field == null && kept.field != null) out.field = kept.field;
  if (out.from == null && out.to == null) {
    if (kept.from != null) out.from = kept.from;
    if (kept.to != null) out.to = kept.to;
  }
  if (!out.oa && kept.oa) out.oa = kept.oa;
  return out;
}
