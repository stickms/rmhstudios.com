/**
 * Names without a cue: a short question that is a person, an institution and perhaps a topic, in any order ("mahmoud
 * johns hopkins", "hinton toronto", "Dr. Fauci NIH", "MIT CSAIL"). No language model is asked. The index decides:
 * runs of the words are tried as an institution, and the words beside one as a researcher on record there. The words
 * a constraint took ("since 2020", "reviews", "open access", "most cited") are set aside first, so "hinton toronto
 * since 2020" is read on its two words left, and the constraint still filters.
 *
 * What it costs: every lookup is a free OpenAlex autocomplete kept a day (`index.server.ts`), and one question may
 * make at most `MAX_LOOKUPS` (14) of them for all of its names, cued or not (`asker` counts them and answers
 * "nothing" past the bound, so nothing more can be confirmed and the words are searched as typed). The offer of an
 * uncued institution (`suggestInstitution` in `resolve.server.ts`) asks at most four more on its own count.
 *
 * What it accepts, so that "brown fat" and "harvard architecture" stay topics:
 *
 *  - an institution nobody cued only when the words beside it are a researcher the index has on record there, with
 *    at least `LEAD_MIN_WORKS` papers (a stray one-paper profile is not a reading), or when the rest of the question
 *    is a second institution and one of the two is given by its initials, or both by two words or more ("MIT
 *    CSAIL"), or when the whole question is one institution's full name or holds its initials;
 *  - an institution named only in part ("berkeley") only with such a researcher, cued or not;
 *  - after a title ("Dr.", "Prof") the name is cued, so a researcher is looked for with or without an institution,
 *    and a name the index does not know is reported.
 */
import { institutionHits, personHits } from './index.server';
import { institutionMatch, LEAD_MIN_WORKS, nameWords, pickInstitution, pickPerson, spelledLike, spellingProbes, type PersonPick } from './match';
import type { InstitutionCandidate, PersonCandidate, Unmatched } from './types';

/** The most index lookups one question may make to settle its names. */
export const MAX_LOOKUPS = 14;
/** Of those, how many runs of words the uncued pass may try as an institution. */
const FREE_PLACE_TRIES = 7;
/** The uncued pass reads questions of two to six words. */
export const FREE_MIN_WORDS = 2;
export const FREE_MAX_WORDS = 6;
/** Words no question of only names holds: with one of these the question is a topic and the pass is not run. */
const TOPIC_WORDS = new Set([
  'on', 'about', 'how', 'why', 'what', 'which', 'when', 'where', 'who', 'does', 'do', 'is', 'are', 'can', 'effect', 'effects',
  'role', 'impact', 'vs', 'versus', 'using', 'between', 'among', 'with', 'without', 'for', 'to', 'a', 'an', 'by', 'from', 'or',
  'not', 'via', 'during', 'after', 'before', 'under', 'over', 'into', 'through', 'against', 'towards', 'toward', 'based',
]);

/** Whether the words could be only names: a few of them, no digits, no word that marks a topic. */
export function couldBeNames(words: readonly string[]): boolean {
  if (words.length < FREE_MIN_WORDS || words.length > FREE_MAX_WORDS) return false;
  return words.every((w) => !/\d/.test(w) && !TOPIC_WORDS.has(w.toLowerCase()) && nameWords(w).length > 0);
}

/** The index, asked a bounded number of times for one question. The same lookup asked twice is counted once. */
export interface Ask {
  institution(text: string): Promise<InstitutionCandidate[]>;
  person(text: string, institutionId: string | null): Promise<PersonCandidate[]>;
  /** How many lookups were made. */
  made(): number;
}

export function asker(max: number = MAX_LOOKUPS): Ask {
  const asked = new Map<string, Promise<unknown>>();
  const once = <T>(key: string, load: () => Promise<T[]>): Promise<T[]> => {
    const have = asked.get(key) as Promise<T[]> | undefined;
    if (have) return have;
    if (asked.size >= max) return Promise.resolve([]);
    const made = load();
    asked.set(key, made);
    return made;
  };
  return {
    institution: (text) => once(`i:${nameWords(text).join(' ')}`, () => institutionHits(text)),
    person: (text, institutionId) => once(`p:${institutionId ?? '-'}:${nameWords(text).join(' ')}`, () => personHits(text, institutionId)),
    made: () => asked.size,
  };
}

export type PersonResult = { status: 'one'; person: PersonCandidate } | { status: 'unmatched'; report: Unmatched };

/**
 * Look a name up, among the institution's researchers when there is one. One match is the person. Several are
 * offered. None there, but a match elsewhere, is offered as 'not-at-institution'. None anywhere is asked again by the
 * name's beginnings (`probe`), and researchers spelled nearly like it are offered. Offered is never applied.
 */
export async function resolvePerson(text: string, institutionId: string | null, ask: Ask, probe = true): Promise<PersonResult> {
  const pick = pickPerson(text, await ask.person(text, institutionId));
  if (pick.status === 'one') return { status: 'one', person: pick.person };
  if (pick.status === 'several') return { status: 'unmatched', report: { kind: 'person', text, reason: 'several', people: pick.people } };
  if (institutionId) {
    const elsewhere = pickPerson(text, await ask.person(text, null));
    const people = elsewhere.status === 'one' ? [elsewhere.person, ...elsewhere.others] : elsewhere.status === 'several' ? elsewhere.people : [];
    if (people.length) return { status: 'unmatched', report: { kind: 'person', text, reason: 'not-at-institution', people } };
  }
  const near = new Map<string, PersonCandidate>();
  for (const start of probe ? spellingProbes(text) : []) {
    for (const hit of await ask.person(start, institutionId)) if (spelledLike(text, hit.name)) near.set(hit.id, hit);
  }
  const people = [...near.values()].sort((a, b) => b.works - a.works).slice(0, 5);
  return { status: 'unmatched', report: { kind: 'person', text, reason: 'none', ...(people.length ? { people } : {}) } };
}

/** The institution a run of words names whole, in the index's order. */
export async function placeOf(text: string, ask: Ask): Promise<InstitutionCandidate | null> {
  return pickInstitution(text, await ask.institution(text), 'exact');
}

/** How many of the institutions a run of words could name are asked about a person. */
const PLACE_CANDIDATES = 3;

export interface PlaceFound {
  hit: InstitutionCandidate;
  /** The words name it whole. */
  exact: boolean;
  /** The name of `names` the index has on record there, and its matches; null when none of them is. */
  name: string | null;
  pick: PersonPick | null;
}

/**
 * The institution a run of words names, for words nobody cued: of the first few hits the words name at all, the
 * first where one of `names` is a researcher on record ("berkeley" beside "doudna" is the University of California's
 * campus, not Berkeley College). With nobody on record at any of them, the first the words name whole, unconfirmed.
 */
export async function placeFor(text: string, names: readonly string[], ask: Ask): Promise<PlaceFound | null> {
  const hits = (await ask.institution(text)).filter((h) => institutionMatch(text, h.name) !== null).slice(0, PLACE_CANDIDATES);
  for (const hit of hits) {
    for (const name of names) {
      const pick = pickPerson(name, await ask.person(name, hit.id));
      if (pick.status !== 'none') return { hit, exact: institutionMatch(text, hit.name) === 'exact', name, pick };
    }
  }
  const whole = hits.find((h) => institutionMatch(text, h.name) === 'exact');
  return whole ? { hit: whole, exact: true, name: null, pick: null } : null;
}

/** A run of the words, `from` inclusive to `to` exclusive, and what the index says it is. */
export interface PlaceRun {
  hit: InstitutionCandidate;
  from: number;
  to: number;
  text: string;
}
export interface PersonRun {
  from: number;
  to: number;
  text: string;
  result: PersonResult;
}
export interface SequenceRead {
  institution: PlaceRun | null;
  /** A second institution that the rest of the question names. */
  second: PlaceRun | null;
  person: PersonRun | null;
}

const join = (words: readonly string[], from: number, to: number) => words.slice(from, to).join(' ');

/**
 * Words that begin with a person's name, which a title or "lab of" cued: the name, then perhaps an institution, then
 * perhaps a topic. An institution is looked for after one, two or three words of name; with none, the longest
 * beginning the index knows as a researcher is the name. Always answers: a cued name nobody matches is reported.
 */
export async function readNamed(words: readonly string[], ask: Ask): Promise<SequenceRead> {
  const n = words.length;
  let held: PlaceRun | null = null;
  for (let from = 1; from <= Math.min(3, n - 1); from++) {
    for (let len = Math.min(3, n - from); len >= 1; len--) {
      const text = join(words, from, from + len);
      const name = join(words, 0, from);
      const place = await placeFor(text, [name], ask);
      if (!place) continue;
      const run: PlaceRun = { hit: place.hit, from, to: from + len, text };
      const pick = place.pick;
      if (pick?.status === 'one') return { institution: run, second: null, person: { from: 0, to: from, text: name, result: { status: 'one', person: pick.person } } };
      if (pick?.status === 'several') {
        return { institution: run, second: null, person: { from: 0, to: from, text: name, result: { status: 'unmatched', report: { kind: 'person', text: name, reason: 'several', people: pick.people } } } };
      }
      // Named whole, with nobody of that name there: kept, to say where the name was looked for.
      if (!held) held = run;
    }
  }
  if (held) {
    const name = join(words, 0, held.from);
    return { institution: held, second: null, person: { from: 0, to: held.from, text: name, result: await resolvePerson(name, held.hit.id, ask) } };
  }
  let last: PersonRun | null = null;
  for (let k = Math.min(3, n); k >= 1; k--) {
    const name = join(words, 0, k);
    const result = await resolvePerson(name, null, ask, k === 1);
    last = { from: 0, to: k, text: name, result };
    if (result.status === 'one' || result.report.reason !== 'none') break;
  }
  return { institution: null, second: null, person: last };
}

/** Whether the words give the institution by initials alone ("mit", "csail"), not by a word of its name. */
function byInitials(text: string, name: string): boolean {
  const have = new Set(nameWords(name));
  return nameWords(text).every((w) => !have.has(w));
}

/**
 * Words nobody cued: an institution somewhere among them, with a researcher on record there beside it, or a second
 * institution. Null when the index confirms no such reading, which is the answer for every topic.
 */
export async function readFree(words: readonly string[], ask: Ask): Promise<SequenceRead | null> {
  const n = words.length;
  // The whole question is one institution's name: every word of it, or initials among them ("mit csail").
  const all = join(words, 0, n);
  const whole = await placeOf(all, ask);
  if (whole && (words.some((w) => byInitials(w, whole.name)) || nameWords(all).length === nameWords(whole.name).length)) {
    return { institution: { hit: whole, from: 0, to: n, text: all }, second: null, person: null };
  }

  const runs: { from: number; to: number }[] = [];
  for (let len = Math.min(3, n - 1); len >= 1; len--) for (let from = 0; from + len <= n; from++) runs.push({ from, to: from + len });
  // An institution stands at either end of a question more often than inside it; longer names first.
  const edge = (r: { from: number; to: number }) => (r.from === 0 || r.to === n ? 0 : 1);
  runs.sort((a, b) => edge(a) - edge(b) || b.to - b.from - (a.to - a.from) || a.from - b.from);

  for (const run of runs.slice(0, FREE_PLACE_TRIES)) {
    const text = join(words, run.from, run.to);
    const sides = [
      { from: 0, to: run.from },
      { from: run.to, to: n },
    ].filter((s) => s.to - s.from >= 1 && s.to - s.from <= 3);
    const place = await placeFor(text, sides.map((s) => join(words, s.from, s.to)), ask);
    if (!place) continue;
    const institution: PlaceRun = { hit: place.hit, ...run, text };
    const side = sides.find((s) => join(words, s.from, s.to) === place.name);
    const pick = place.pick;
    if (side && place.name && pick) {
      if (pick.status === 'one' && pick.person.works >= LEAD_MIN_WORKS) {
        return { institution, second: null, person: { ...side, text: place.name, result: { status: 'one', person: pick.person } } };
      }
      if (pick.status === 'several' && (pick.people[0]?.works ?? 0) >= LEAD_MIN_WORKS) {
        return { institution, second: null, person: { ...side, text: place.name, result: { status: 'unmatched', report: { kind: 'person', text: place.name, reason: 'several', people: pick.people } } } };
      }
    }
    // "MIT CSAIL": the rest of the question is another institution, named in a way a topic is not.
    const rest = sides.length === 1 && sides[0] && sides[0].to - sides[0].from === n - (run.to - run.from) ? sides[0] : null;
    if (place.exact && rest) {
      const other = join(words, rest.from, rest.to);
      const second = await placeOf(other, ask);
      const initials = !!second && (byInitials(other, second.name) || byInitials(text, place.hit.name));
      const long = nameWords(other).length >= 2 && nameWords(text).length >= 2;
      if (second && second.id !== place.hit.id && (initials || long)) {
        return { institution, second: { hit: second, ...rest, text: other }, person: null };
      }
    }
  }
  return null;
}
