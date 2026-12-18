/**
 * Whether a name the reader typed is the name of a row the index returned. Pure and client-safe.
 *
 * The index's autocomplete answers with whatever starts like the words, so a hit is not yet a match: "climate change"
 * returns "Environment and Climate Change Canada", and "wet" returns a researcher named Wet. These rules decide when
 * a hit may become a filter. When they cannot decide, nothing is applied and the hits are offered to the reader.
 */
import type { InstitutionCandidate, PersonCandidate } from './types';

/** Case and diacritics folded, split on anything that is not a letter or digit. */
export function nameWords(s: string): string[] {
  return s
    .normalize('NFKD')
    .replace(/\p{M}/gu, '')
    .toLowerCase()
    .split(/[^\p{L}\p{N}]+/u)
    .filter(Boolean);
}

/** Words every institution name may hold and that identify none. */
const GENERIC = new Set([
  'university', 'universitat', 'universite', 'universidad', 'universidade', 'universita', 'universiteit', 'college', 'institute',
  'institut', 'instituto', 'school', 'hospital', 'center', 'centre', 'of', 'the', 'for', 'and', 'at', 'in', 'de', 'del', 'di',
  'la', 'le', 'der', 'des', 'du', 'national', 'medical', 'medicine', 'technology', 'science', 'sciences', 'research', 'system',
  'foundation', 'clinic', 'laboratory', 'academy', 'state', 'health',
]);
const ACRONYM_SKIP = new Set(['of', 'the', 'for', 'and', 'at', 'in', 'de', 'del', 'di', 'la', 'le', 'der', 'des', 'du']);

/**
 * How well typed words name an institution:
 *
 *  - 'exact': every typed word is in the name, and the typed words cover every word of the name that identifies it
 *    ("johns hopkins" and "Johns Hopkins University"; "stanford" and "Stanford University"), or a typed word may be
 *    the initials of words that follow one another in the name ("mit", "ucla", "uc berkeley").
 *  - 'partial': every typed word is in the name and they cover at least half of its identifying words ("berkeley"
 *    and "University of California, Berkeley").
 *  - null: anything else.
 *
 * A cue ("at …", "… lab") accepts 'partial'. Words nobody cued are only ever offered, and only on 'exact'.
 */
export function institutionMatch(typed: string, name: string): 'exact' | 'partial' | null {
  const want = nameWords(typed);
  const have = nameWords(name);
  if (want.length === 0 || have.length === 0) return null;
  // Each typed word is a word of the name, or the initials of words that follow one another in it ("uc berkeley").
  const significant = have.map((w, i) => ({ w, i })).filter((x) => !ACRONYM_SKIP.has(x.w));
  const covered = new Set<number>();
  for (const w of want) {
    const at = have.indexOf(w);
    if (at >= 0) {
      covered.add(at);
      continue;
    }
    let run: { w: string; i: number }[] | null = null;
    if (w.length >= 2 && w.length <= 6) {
      for (let start = 0; start + w.length <= significant.length && !run; start++) {
        const slice = significant.slice(start, start + w.length);
        if (slice.map((x) => x.w[0]).join('') === w) run = slice;
      }
    }
    if (!run) return null;
    for (const x of run) covered.add(x.i);
  }
  const distinctive = have.map((w, i) => ({ w, i })).filter((x) => !GENERIC.has(x.w));
  // A name made only of generic words ("National Institute of Health") is matched by all of its words.
  if (distinctive.length === 0) return covered.size >= significant.length ? 'exact' : null;
  const hit = distinctive.filter((x) => covered.has(x.i)).length;
  if (hit === distinctive.length) return 'exact';
  return hit > 0 && hit * 2 >= distinctive.length ? 'partial' : null;
}

/**
 * The hit that names the institution, in the index's own order (largest first). At 'partial', the level a cue
 * allows, the first hit that matches at all: "berkeley" is the University of California's campus before it is
 * Berkeley College. At 'exact', the first hit named whole.
 */
export function pickInstitution(typed: string, hits: readonly InstitutionCandidate[], level: 'exact' | 'partial'): InstitutionCandidate | null {
  if (level === 'exact') return hits.find((h) => institutionMatch(typed, h.name) === 'exact') ?? null;
  return hits.find((h) => institutionMatch(typed, h.name) !== null) ?? null;
}

/**
 * Whether the typed words are this person's name: each typed word is one of the name's words, or an initial of one
 * ("j doudna" and "Jennifer A. Doudna"). At least one typed word must be a whole word of the name.
 */
export function personMatch(typed: string, name: string): boolean {
  const want = nameWords(typed);
  const have = nameWords(name);
  if (want.length === 0) return false;
  let whole = 0;
  for (const w of want) {
    if (have.includes(w)) whole++;
    else if (!(w.length === 1 && have.some((h) => h.startsWith(w)))) return false;
  }
  return whole > 0;
}

export type PersonPick =
  | { status: 'one'; person: PersonCandidate; others: PersonCandidate[] }
  | { status: 'several'; people: PersonCandidate[] }
  | { status: 'none' };

/** A lone match, or one with five times the papers of the next (and at least twenty), is the person meant. */
const LEAD = 5;
export const LEAD_MIN_WORKS = 20;

/**
 * Choose among the index's hits for a name. One match is the person. Several are the person only when one of them
 * has far more papers than the rest (a head of a lab beside students who share the surname); otherwise they are
 * offered and none is applied.
 */
export function pickPerson(typed: string, hits: readonly PersonCandidate[]): PersonPick {
  const matches = hits.filter((h) => personMatch(typed, h.name)).sort((a, b) => b.works - a.works || b.citations - a.citations);
  const first = matches[0];
  if (!first) return { status: 'none' };
  const second = matches[1];
  if (!second) return { status: 'one', person: first, others: [] };
  if (first.works >= LEAD_MIN_WORKS && first.works >= LEAD * second.works) return { status: 'one', person: first, others: matches.slice(1, 5) };
  return { status: 'several', people: matches.slice(0, 5) };
}

/** Damerau-Levenshtein distance (adjacent transpositions count once). */
export function editDistance(a: string, b: string): number {
  const rows = a.length + 1;
  const cols = b.length + 1;
  const d: number[][] = Array.from({ length: rows }, (_, i) => Array.from({ length: cols }, (_, j) => (i === 0 ? j : j === 0 ? i : 0)));
  for (let i = 1; i < rows; i++) {
    for (let j = 1; j < cols; j++) {
      const cost = a[i - 1] === b[j - 1] ? 0 : 1;
      let v = Math.min((d[i - 1]?.[j] ?? 0) + 1, (d[i]?.[j - 1] ?? 0) + 1, (d[i - 1]?.[j - 1] ?? 0) + cost);
      if (i > 1 && j > 1 && a[i - 1] === b[j - 2] && a[i - 2] === b[j - 1]) v = Math.min(v, (d[i - 2]?.[j - 2] ?? 0) + 1);
      (d[i] as number[])[j] = v;
    }
  }
  return d[rows - 1]?.[cols - 1] ?? 0;
}

/** Whether a name holds a word spelled nearly like `typed`: within a third of its length, and never the same word. */
export function spelledLike(typed: string, name: string): boolean {
  const w = nameWords(typed).sort((a, b) => b.length - a.length)[0];
  if (!w || w.length < 5) return false;
  const limit = Math.max(1, Math.floor(w.length / 3));
  return nameWords(name).some((n) => n !== w && Math.abs(n.length - w.length) <= limit && editDistance(w, n) <= limit);
}

/** The shorter beginnings of a name's longest word to ask the autocomplete with when the name itself finds nobody. */
export function spellingProbes(typed: string): string[] {
  const w = nameWords(typed).sort((a, b) => b.length - a.length)[0];
  if (!w || w.length < 6) return [];
  return [...new Set([w.slice(0, w.length - 2), w.slice(0, Math.max(4, w.length - 4)), w.slice(0, 5)])].filter((p) => p.length >= 4 && p !== w).slice(0, 3);
}
