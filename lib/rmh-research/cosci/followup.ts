/**
 * "Later papers that use a limitation's words": among the most cited papers that cite a paper, those whose title,
 * keywords or abstract share a stated limitation's distinctive words. Pure and client-safe.
 *
 * It matches words, nothing more, and never claims a paper answers the limitation. A word most of the citers use is
 * the paper's own topic (sleep, duration, obesity for a sleep paper) and never counts; a match needs two shared words,
 * one of them rare among the citers. The words shown are the limitation's own, as the authors wrote them.
 */
import { ACADEMIC, GENERAL, STOP, stem } from '../passages/lexicon';

/** A citing paper reduced to what matching needs. Its abstract is never kept, only the stems of its words. */
export interface CiterText {
  id: string;
  title: string;
  year: number | null;
  citedBy: number;
  stems: string[];
  /** 'abstract' when OpenAlex gave one; 'title-keywords' when only those were there to read. */
  from: 'abstract' | 'title-keywords';
}

export interface FollowupMatch {
  work: { id: string; title: string; year: number | null; citedBy: number };
  /** The limitation's own words that the paper shares, in the order the limitation uses them. */
  words: string[];
  from: CiterText['from'];
}

/** A stem in more than this share of citers is the seed's topic, and never a reason. */
export const TOPIC_SHARE = 0.35;
/** A stem in at most this share of citers is distinctive. */
export const DISTINCT_SHARE = 0.15;
export const FOLLOWUP_MATCHES = 5;

const LATIN = /^\p{Script=Latin}+$/u;
/**
 * The stem a word is compared by. The shared stemmer keeps a final e ("hormone") that it removes with a plural
 * ("hormones" gives "hormon"), so a final e is dropped here and both forms meet.
 */
function key(word: string): string {
  const s = stem(word);
  return s.length > 3 && s.endsWith('e') ? s.slice(0, -1) : s;
}
const DROPPED_STEMS = new Set([...ACADEMIC, ...GENERAL].map(key));

/** The words worth comparing, as [stem, surface form] in the order they appear, each stem once. */
export function contentWords(text: string): [string, string][] {
  const seen = new Map<string, string>();
  for (const w of text.toLowerCase().match(/\p{L}+/gu) ?? []) {
    if (!LATIN.test(w) || w.length < 3 || STOP.has(w) || ACADEMIC.has(w) || GENERAL.has(w)) continue;
    const s = key(w);
    if (DROPPED_STEMS.has(s) || seen.has(s)) continue;
    seen.set(s, w);
  }
  return [...seen];
}

/** A citer from the parts OpenAlex gives: title, keywords and the abstract text when there is one. */
export function citerText(
  row: { id: string; title: string; year: number | null; citedBy: number },
  keywords: readonly string[],
  abstract: string | null,
): CiterText {
  const text = [row.title, ...keywords, abstract ?? ''].join(' ');
  return { ...row, stems: contentWords(text).map(([s]) => s), from: abstract ? 'abstract' : 'title-keywords' };
}

/** For each limitation, the citers that share its distinctive words: best first, at most `FOLLOWUP_MATCHES`. */
export function matchFollowups(sentences: readonly string[], citers: readonly CiterText[]): FollowupMatch[][] {
  const n = citers.length;
  const df = new Map<string, number>();
  const sets = citers.map((c) => new Set(c.stems));
  for (const set of sets) for (const s of set) df.set(s, (df.get(s) ?? 0) + 1);

  return sentences.map((sentence) => {
    const words = contentWords(sentence).filter(([s]) => (df.get(s) ?? 0) > 0 && (df.get(s) ?? 0) / n <= TOPIC_SHARE);
    const scored: { c: CiterText; words: string[]; score: number }[] = [];
    citers.forEach((c, i) => {
      const shared = words.filter(([s]) => sets[i]!.has(s));
      if (shared.length < 2) return;
      if (!shared.some(([s]) => (df.get(s) ?? 0) / n <= DISTINCT_SHARE)) return;
      const score = shared.reduce((sum, [s]) => sum + Math.log(n / (df.get(s) ?? 1)), 0);
      scored.push({ c, words: shared.map(([, w]) => w), score });
    });
    scored.sort((a, b) => b.score - a.score || b.c.citedBy - a.c.citedBy || (a.c.id < b.c.id ? -1 : a.c.id > b.c.id ? 1 : 0));
    return scored.slice(0, FOLLOWUP_MATCHES).map(({ c, words }) => ({
      work: { id: c.id, title: c.title, year: c.year, citedBy: c.citedBy },
      words,
      from: c.from,
    }));
  });
}
