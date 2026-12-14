/**
 * Paragraphs into sentences. Each paragraph is read as display text (whitespace collapsed, a line-final hyphen joined
 * to a lower-case continuation) with a map back to raw offsets, so a sentence shown is always a slice of the page.
 */
import { quoteKey } from './anchor';
import { cueOf, findingStrength } from './cues';
import type { Para, SectionKind } from './layout';
import type { Cue } from './types';

export interface Sentence {
  /** its index among all the document's sentences */
  id: number;
  page: number;
  /** raw offsets into pageText(page) */
  start: number;
  end: number;
  text: string;
  section: string | null;
  kind: SectionKind | null;
  para: number;
  /** its place in the paragraph */
  first: boolean;
  last: boolean;
  /** the id of the sentence before it in the same paragraph, or -1 */
  prev: number;
  eligible: boolean;
  cue: Cue | null;
  finding: number;
  cites: number;
  anaphoric: boolean;
}

/** Words before a full stop that do not end a sentence. Compared lower-cased, without the stop. */
const ABBREVIATIONS = new Set([
  'al', 'e.g', 'i.e', 'eg', 'ie', 'fig', 'figs', 'eq', 'eqs', 'ref', 'refs', 'no', 'nos', 'vs', 'cf', 'approx', 'ca',
  'dr', 'mr', 'mrs', 'ms', 'prof', 'st', 'vol', 'vols', 'pp', 'p', 'ed', 'eds', 'ch', 'sect', 'sec', 'art', 'para',
  'resp', 'viz', 'incl', 'jr', 'sr', 'etc', 'n', 'nr', 'tab', 'suppl', 'est', 'inc', 'ltd', 'co', 'dept', 'univ',
]);

/** A stop, any closing quotes, space, then a letter that is not lower case (caseless scripts such as Arabic count). */
const END = /([.?!\u061f])(["”’')\]]*)(\s+)(?=["“‘([]?[\p{Lu}\p{Lt}\p{Lo}\p{N}])/gu;

/** Whether the full stop at `i` ends a sentence, given the text before it. */
function ends(text: string, i: number, next: string): boolean {
  if (text.charAt(i) !== '.') return true;
  const before = text.slice(0, i);
  const token = (before.match(/(\S+)$/)?.[1] ?? '').replace(/^[(“"‘[]+/, '');
  if (!token) return true;
  const lower = token.toLowerCase();
  if (ABBREVIATIONS.has(lower)) return false;
  // single initials and runs of them: "J. Smith", "U.S. data"
  if (/^(\p{Lu}\.)*\p{Lu}$/u.test(token)) return false;
  // a section or item number followed by more digits: "Section 2. 3" is rare, "2.1" never reaches here
  if (/^\d+$/.test(token) && /^\d/.test(next)) return false;
  return true;
}

/** Splits plain text into [start, end) sentence spans, trimmed. */
export function splitSentences(text: string): [number, number][] {
  const out: [number, number][] = [];
  let from = 0;
  END.lastIndex = 0;
  for (let m = END.exec(text); m; m = END.exec(text)) {
    const stop = m.index;
    const after = stop + 1 + m[2]!.length;
    const next = text.slice(after + m[3]!.length);
    if (!ends(text, stop, next)) continue;
    push(out, text, from, after);
    from = after + m[3]!.length;
  }
  push(out, text, from, text.length);
  return out;
}

function push(out: [number, number][], text: string, a: number, b: number) {
  while (a < b && /\s/.test(text.charAt(a))) a++;
  while (b > a && /\s/.test(text.charAt(b - 1))) b--;
  if (b > a) out.push([a, b]);
}

/** The paragraph as display text, with each display character's raw offset (-1 for an inserted space). */
export function displayOf(para: Para, pageText: string): { text: string; at: number[] } {
  let text = '';
  const at: number[] = [];
  para.lines.forEach((line, li) => {
    const raw = pageText.slice(line.start, line.end);
    if (li > 0) {
      const joinHyphen = /\p{L}[-­‐]$/u.test(text) && /^\s*\p{Ll}/u.test(raw);
      if (joinHyphen) {
        text = text.slice(0, -1);
        at.pop();
      } else if (text && !text.endsWith(' ')) {
        text += ' ';
        at.push(-1);
      }
    }
    for (let i = 0; i < raw.length; i++) {
      const c = raw.charAt(i);
      if (/\s/.test(c)) {
        if (text && !text.endsWith(' ')) {
          text += ' ';
          at.push(line.start + i);
        }
        continue;
      }
      text += c;
      at.push(line.start + i);
    }
  });
  return { text, at };
}

const CAPTION = /^(fig\.?|figure|table|tab\.|plate|scheme)\s*[\dIVX]/i;
const CONTACT = /\S+@\S+\.\S+|https?:\/\/|\bwww\.|\bdoi\.org\//i;
const BRACKET_CITE = /\[\d+(?:\s*[,–-]\s*\d+)*\]/g;
const AUTHOR_YEAR = /\([^()]*?\b(?:1[6-9]|20)\d{2}[a-z]?\b[^()]*\)/g;
const ANAPHORA = /^(this|these|it|as such|thus|such)\b/i;

export function sentencesOf(paras: readonly Para[], texts: readonly string[]): Sentence[] {
  const out: Sentence[] = [];
  // Some PDFs carry the text twice (a hidden review layer): a sentence already read is not offered again.
  const seen = new Set<string>();
  for (const para of paras) {
    const { text, at } = displayOf(para, texts[para.page - 1]!);
    const spans = splitSentences(text);
    let prevId = -1;
    spans.forEach(([a0, b], si) => {
      let a = a0;
      // "Abstract: Rapid advances ..." reads from "Rapid"
      const lead = /^abstract\b[\s:.—–-]*/i.exec(text.slice(a, b));
      if (lead && b - a > lead[0].length) a += lead[0].length;
      const start = at[a];
      const end = at[b - 1];
      if (start === undefined || end === undefined || start < 0 || end < 0) return;
      const s = text.slice(a, b);
      const words = (s.match(/\S+/g) ?? []).length;
      const visible = s.replace(/\s/g, '');
      const digits = (visible.match(/\d/g) ?? []).length;
      const key = quoteKey(s);
      const repeat = seen.has(key);
      seen.add(key);
      const eligible =
        !repeat &&
        words >= 8 &&
        words <= 70 &&
        !CAPTION.test(s) &&
        digits <= 0.4 * visible.length &&
        !CONTACT.test(s) &&
        /[.?!\u061f]["”’')\]]*$/.test(s) &&
        /^["“‘([]?[\p{Lu}\p{Lt}\p{Lo}\p{N}]/u.test(s);
      const id = out.length;
      out.push({
        id,
        page: para.page,
        start,
        end: end + 1,
        text: s,
        section: para.section,
        kind: para.kind,
        para: para.n,
        first: si === 0,
        last: si === spans.length - 1,
        prev: prevId,
        eligible,
        cue: cueOf(s),
        finding: findingStrength(s),
        cites: (s.match(BRACKET_CITE) ?? []).length + (s.match(AUTHOR_YEAR) ?? []).length,
        anaphoric: ANAPHORA.test(s),
      });
      prevId = id;
    });
  }
  return out;
}
