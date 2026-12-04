/**
 * The search boxes' matcher (owner 2026-12-04: "filter by med school name but also acronyms ... and be more fuzzy with
 * state, city, etc"): the index, the live page and the activity rail all ask it, through `filterSchools` and the live
 * reader. Pure and client-safe. The list import keeps the stricter `schoolMatches` (a name it resolves must name ONE
 * school, so it must not guess).
 *
 * A search matches a school when the stricter rule does (a fragment of any name, or exactly its initials), or when
 * EVERY word typed matches something about it, in any order:
 *  - a word, or the start of one, in any name the school goes by (the registry's, the sources' aliases, the common
 *    names in `SEARCH_TERMS`), its city, its state's code or name, or its degree ("MD", "DO");
 *  - its initials, exactly or their start from three letters ("UNC" for University of North Carolina Chapel Hill),
 *    also as the medical school ("TUSM", "BUSM", "DUSOM": the initials and "SM", "SOM", "MC", "CM" or "COM");
 *  - "U" and the start of a name word, from four letters ("UChicago", "UPenn", "UMich");
 *  - with one typo from five letters, two from eight ("harvrd", "pittsburg", "stanfrod", "durhm");
 * while the generic words ("university", "school", "of", ...) never decide a match on their own. One or two letters
 * match only a whole word, a state code or initials, so "CA" is California, never every name holding "ca".
 */
import { foldSearch, initialsOf, schoolMatches } from './school-names';
import { stateNameOf } from './state-names';

export interface SearchableSchool {
  slug?: string;
  name: string;
  shortName: string;
  city?: string;
  state?: string;
  degree?: string;
  /** Other names the sources know the school by (their alias keys). */
  terms?: readonly string[];
}

/**
 * The names and acronyms people use that are not in the registry's names or derivable from them: the medical school's
 * own name (Pritzker, Feinberg, Geisel ...) and its usual initials. Keyed by registry slug (`schools.json`; the test
 * checks every key is a school).
 */
export const SEARCH_TERMS: Readonly<Record<string, readonly string[]>> = {
  'albert-einstein': ['AECOM', 'Einstein'],
  brown: ['Warren Alpert', 'Alpert'],
  'case-western': ['CWRU'],
  chicago: ['Pritzker', 'UChicago'],
  colorado: ['CU Anschutz', 'Anschutz'],
  columbia: ['P&S', 'VP&S', 'Vagelos', 'CUIMC'],
  cornell: ['Weill Cornell', 'WCM', 'Weill'],
  dartmouth: ['Geisel'],
  hofstra: ['Zucker'],
  illinois: ['UIC'],
  jefferson: ['Sidney Kimmel', 'SKMC', 'Kimmel'],
  'johns-hopkins': ['JHMI', 'Hopkins'],
  loyola: ['Stritch'],
  miami: ['Miller'],
  michigan: ['UMich', 'Michigan Medicine'],
  minnesota: ['UMN'],
  'mount-sinai': ['ISMMS', 'MSSM', 'Sinai'],
  'north-carolina': ['UNC', 'UNC Chapel Hill'],
  northwestern: ['Feinberg', 'FSM'],
  pennsylvania: ['Penn', 'UPenn', 'Perelman', 'PSOM'],
  pittsburgh: ['Pitt', 'UPMC'],
  'stony-brook': ['Renaissance'],
  temple: ['Lewis Katz', 'Katz', 'LKSOM'],
  'texas-a-m': ['TAMU'],
  'university-of-california-los-angeles': ['David Geffen', 'Geffen', 'DGSOM'],
  'university-of-south-florida': ['Morsani'],
  'university-of-southern-california': ['Keck'],
  'university-of-texas-houston': ['McGovern', 'UTHealth'],
  'university-of-texas-san-antonio': ['UTHSCSA', 'UT Health San Antonio'],
  'university-of-texas-southwestern': ['UTSW', 'UT Southwestern'],
  vanderbilt: ['VUMC'],
  virginia: ['UVA'],
  washington: ['UW', 'UWSOM'],
  'washington-university-saint-louis': ['WashU', 'WUSM', 'WUSTL'],
};

/** Words that say what every school is: typed among others they are skipped; typed alone the stricter rule decides. */
const GENERIC = new Set([
  'of',
  'the',
  'at',
  'and',
  'in',
  'for',
  'a',
  'an',
  'university',
  'univ',
  'school',
  'medicine',
  'medical',
  'med',
  'college',
  'som',
  'sm',
]);
/** The medical school's suffixes on a university's initials: "TU" + "SM" is TUSM. */
const SCHOOL_SUFFIXES = ['sm', 'som', 'mc', 'cm', 'com'];

/** Optimal string alignment distance (a swap of two neighbours is one edit), stopping once it passes `max`. */
export function editDistance(a: string, b: string, max: number): number {
  if (Math.abs(a.length - b.length) > max) return max + 1;
  let prev2: number[] = [];
  let prev = Array.from({ length: b.length + 1 }, (_, j) => j);
  for (let i = 1; i <= a.length; i++) {
    const cur = [i];
    let best = i;
    for (let j = 1; j <= b.length; j++) {
      const cost = a[i - 1] === b[j - 1] ? 0 : 1;
      let v = Math.min(prev[j]! + 1, cur[j - 1]! + 1, prev[j - 1]! + cost);
      if (i > 1 && j > 1 && a[i - 1] === b[j - 2] && a[i - 2] === b[j - 1]) v = Math.min(v, prev2[j - 2]! + 1);
      cur.push(v);
      best = Math.min(best, v);
    }
    if (best > max) return max + 1;
    prev2 = prev;
    prev = cur;
  }
  return prev[b.length]!;
}

const typosAllowed = (n: number): number => (n >= 8 ? 2 : n >= 5 ? 1 : 0);

/** "st louis", "mt sinai": the short forms people type for words the names spell out. */
const SHORT_FORMS: Readonly<Record<string, string>> = { st: 'saint', mt: 'mount', ft: 'fort' };

interface Index {
  /** Words of the names the school goes by (the loose rules read only these). */
  names: Set<string>;
  /** Those and the place words: city, state code and name, degree. */
  words: Set<string>;
  initials: Set<string>;
}

function indexOf(s: SearchableSchool): Index {
  // The curated terms are names and acronyms already: their words count, never their initials ("CU Anschutz" is no "CA").
  const curated = (s.slug && SEARCH_TERMS[s.slug]) || [];
  const names = new Set<string>();
  const initials = new Set<string>();
  for (const n of [s.name, s.shortName, ...(s.terms ?? []), ...curated]) {
    const folded = foldSearch(n);
    for (const w of folded.split(' ')) if (w) names.add(w);
    // "P&S" is also "ps"; "UT Southwestern" is also "utsouthwestern".
    if (folded.includes(' ') && folded.length <= 16) names.add(folded.replace(/ /g, ''));
    if (curated.includes(n)) continue;
    const i = initialsOf(n);
    if (i.length < 2) continue;
    initials.add(i);
    // The medical school of a university or college: "Tufts University" is also TUSM, "Duke University" DUSOM.
    if (/\b(university|college)\b/.test(folded)) for (const suffix of SCHOOL_SUFFIXES) initials.add(i + suffix);
  }
  const words = new Set(names);
  for (const place of [s.city, s.state, s.state ? stateNameOf(s.state.toUpperCase()) : undefined, s.degree]) {
    if (!place) continue;
    for (const w of foldSearch(place).split(' ')) if (w) words.add(w);
  }
  return { names, words, initials };
}

/** How well one typed word matches: 0 exactly, 1 as the start of a word or initials, 2 loosely, null not at all. */
function tokenTier(token: string, ix: Index): 0 | 1 | 2 | null {
  if (ix.words.has(token) || ix.initials.has(token)) return 0;
  if (token.length === 2) {
    // Two letters are a state, a word or initials, not the start of every name holding them ("CA" is California).
    for (const w of ix.words) if (w.startsWith(token)) return 2;
    return null;
  }
  for (const w of ix.words) if (w.startsWith(token)) return 1;
  if (token.length >= 3) for (const i of ix.initials) if (i.startsWith(token)) return 1;
  // "uchicago", "upenn": U and the start of a word of the school's own names (never its city or state).
  if (token.length >= 4 && token[0] === 'u') {
    const rest = token.slice(1);
    for (const w of ix.names) if (w.length >= rest.length && w.startsWith(rest)) return 2;
  }
  const max = typosAllowed(token.length);
  if (max === 0) return null;
  // Typos count against every word, the city and state too ("durhm", "massachusets").
  for (const w of ix.words) {
    if (w.length < 4) continue;
    // The whole word, or the part of it typed so far ("harvrd" for harvard, "stanfo" mid-word).
    if (editDistance(token, w, max) <= max) return 2;
    if (w.length > token.length && editDistance(token, w.slice(0, token.length), max) <= max) return 2;
  }
  return null;
}

/**
 * How well a search matches a school: 0 exactly (every word typed is a word, code or initials of it, or the whole text
 * is part of one of its names), 1 when some word is only the start of one, 2 when some word matched only loosely (a
 * typo, "U" and a name), null when it does not match. An empty search is 0 for every school.
 */
export function searchTier(s: SearchableSchool, q: string): 0 | 1 | 2 | null {
  const needle = foldSearch(q);
  if (!needle) return q.trim() === '' ? 0 : null;
  // A phrase that is part of a name as written ("keck school of medicine", "southern cal").
  if (needle.includes(' ') && schoolMatches(s, q)) return 0;
  const tokens = needle
    .split(' ')
    .map((t) => SHORT_FORMS[t] ?? t)
    .filter((t) => !GENERIC.has(t));
  if (tokens.length === 0) return schoolMatches(s, q) ? 1 : null;
  const ix = indexOf(s);
  let worst: 0 | 1 | 2 = 0;
  for (const t of tokens) {
    const tier = tokenTier(t, ix);
    if (tier === null) return null;
    if (tier > worst) worst = tier;
  }
  return worst;
}

/** Whether a search matches a school at all (see `searchTier`). */
export const searchMatches = (s: SearchableSchool, q: string): boolean => searchTier(s, q) !== null;

/**
 * The schools a search box finds: those at the best tier any school reaches, so "UNC" lists UNC and not every school
 * whose initials start with it, and a typo widens the search only when nothing matches as typed. Order is kept.
 */
export function searchSchools<T extends SearchableSchool>(schools: readonly T[], q: string | undefined): T[] {
  if (!q?.trim()) return [...schools];
  const tiers = schools.map((s) => searchTier(s, q));
  const best = Math.min(...tiers.map((t) => (t === null ? 3 : t)));
  return best === 3 ? [] : schools.filter((_, i) => tiers[i] === best);
}
